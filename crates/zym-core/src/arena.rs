//! Chunked append-only arena with Base/Scratch region separation.

use std::cell::{RefCell, UnsafeCell};
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering};

use foldhash::fast::FixedState;
use parking_lot::{Mutex, RwLock};
use std::hash::{BuildHasher, Hasher};

use crate::coeff::{BigArena, Coeff8};
use crate::intern::{ShardedIndex, Slot8};
use crate::mp::BigFloat;
use crate::node::{
    custom_fun_flags, fun_flags, fun_kind_from_flags, is_custom_fun_flags, ExprId, ExtKind,
    ExtNode, FeatFlags, FunKind, Node8, NodeFlags, NodeMeta, Op, WIDE_ARITY,
};
use crate::symbol::{SymbolId, SymbolTable};

/// Source of the monotonic [`Arena::uid`] values. Starts at 1 so a zeroed
/// cache slot can never name a live arena.
static NEXT_ARENA_UID: AtomicU64 = AtomicU64::new(1);

#[inline]
fn next_arena_uid() -> u64 {
    NEXT_ARENA_UID.fetch_add(1, Ordering::Relaxed)
}

/// Nodes (and their SoA metadata/coefficients) use 64K-entry chunks as
/// specified by the architecture. Children use larger chunks so that a wide
/// node with up to `MAX_FLAT_ARITY` children still fits contiguously in one
/// chunk (its length header plus all child ids).
pub const NODE_CHUNK_SHIFT: usize = 16;
pub const CHILDREN_CHUNK_SHIFT: usize = 18;
pub const MAX_CHUNKS: usize = 1024;

/// Arenas with at most this many interning shards are private construction
/// sites (the factoring front ends create `Arena::new(1)` per call). Their
/// chunk directories start at [`INITIAL_CHUNKS`] slots instead of reserving
/// the whole table; [`ChunkedVec::CAPACITY`] is unchanged either way.
const COMPACT_ARENA_SHARDS: usize = 8;

/// Directory slots a fresh [`ChunkedVec`] starts with. The directory doubles
/// on demand up to [`MAX_CHUNKS`], so [`ChunkedVec::CAPACITY`] is always
/// available; only the eager reservation of the whole table is avoided.
const INITIAL_CHUNKS: usize = 16;

/// One generation of a chunk directory.
///
/// A published generation is immutable except through its atomic slots, so a
/// reader that loaded it keeps a valid table while a larger generation is
/// installed. Growth copies the installed chunk pointers and leaves the old
/// generation alive until the vector is dropped.
struct ChunkDir<T> {
    slots: Box<[AtomicPtr<UnsafeCell<MaybeUninit<T>>>]>,
}

impl<T> ChunkDir<T> {
    fn new(cap: usize) -> Self {
        let mut slots = Vec::with_capacity(cap);
        slots.resize_with(cap, || AtomicPtr::new(std::ptr::null_mut()));
        Self {
            slots: slots.into_boxed_slice(),
        }
    }
}

/// Directory generations plus ownership of every chunk allocation.
struct DirState<T> {
    /// Live generation. Growth replaces this box (the payload address is
    /// stable) and retires the old one instead of mutating it.
    current: Box<ChunkDir<T>>,
    /// Superseded generations. A reader may still hold a pointer to one, so
    /// they are freed only when the vector is dropped.
    retired: Vec<Box<ChunkDir<T>>>,
    /// Chunk allocations, owned exactly once. Growth copies the published
    /// pointers, never the payloads.
    chunks: Vec<Box<[UnsafeCell<MaybeUninit<T>>]>>,
}

/// Lock-free-read, chunked append-only vector.
///
/// Indices are allocated with atomic `fetch_add`; a published id is only ever
/// read after the corresponding write has happened before the id was made
/// visible (intern index insertion or symbol-map insertion under a release
/// lock), so reads need no locks. `T` is usually a `Copy` POD, but owned
/// values are also supported: for types that need dropping, every index below
/// `len()` must be written exactly once (symbols reserve one slot at a time),
/// because gaps left by [`ChunkedVec::reserve_no_cross`] are only valid for
/// `Copy` payloads.
pub struct ChunkedVec<T, const SHIFT: usize = NODE_CHUNK_SHIFT> {
    /// Live directory generation. Growth installs a bigger generation with a
    /// `Release` store after it is fully populated; readers `Acquire` it.
    dir: AtomicPtr<ChunkDir<T>>,
    /// Growth lock and chunk ownership. The hot read path never takes it.
    state: Mutex<DirState<T>>,
    len: AtomicUsize,
}

// Safety: all writes target indices that were uniquely reserved; all reads
// target indices whose writes happened-before publication.
unsafe impl<T: Send, const SHIFT: usize> Send for ChunkedVec<T, SHIFT> {}
unsafe impl<T: Sync, const SHIFT: usize> Sync for ChunkedVec<T, SHIFT> {}

impl<T, const SHIFT: usize> ChunkedVec<T, SHIFT> {
    pub const SIZE: usize = 1 << SHIFT;
    pub const CAPACITY: usize = MAX_CHUNKS * Self::SIZE;

    /// Creates a vector whose chunk directory starts at [`INITIAL_CHUNKS`]
    /// slots and doubles on demand. Pushing past the initial table copies it
    /// once; the full [`Self::CAPACITY`] stays available.
    pub fn new() -> Self {
        Self::with_dir(INITIAL_CHUNKS)
    }

    /// Creates a vector with the whole [`MAX_CHUNKS`]-slot directory reserved
    /// up front. Shared multi-shard arenas use this so that a growth copy can
    /// never happen under concurrent interning.
    pub(crate) fn new_full() -> Self {
        Self::with_dir(MAX_CHUNKS)
    }

    fn with_dir(initial: usize) -> Self {
        let initial = initial.clamp(1, MAX_CHUNKS);
        let dir = Box::new(ChunkDir::new(initial));
        let ptr: *const ChunkDir<T> = &*dir;
        Self {
            dir: AtomicPtr::new(ptr as *mut ChunkDir<T>),
            state: Mutex::new(DirState {
                current: dir,
                retired: Vec::new(),
                chunks: Vec::new(),
            }),
            len: AtomicUsize::new(0),
        }
    }

    #[inline(always)]
    fn live_dir(&self) -> &ChunkDir<T> {
        // Safety: the pointer always addresses a generation owned by `state`;
        // a generation is replaced only after the new one is fully built.
        unsafe { &*self.dir.load(Ordering::Acquire) }
    }

    /// Installed chunk for `ci`, if the live directory covers that index and
    /// the chunk has been materialised.
    #[inline(always)]
    fn installed_chunk(&self, ci: usize) -> Option<*mut UnsafeCell<MaybeUninit<T>>> {
        let slot = self.live_dir().slots.get(ci)?;
        let ptr = slot.load(Ordering::Acquire);
        if ptr.is_null() {
            None
        } else {
            Some(ptr)
        }
    }

    #[inline(always)]
    fn chunk_index(idx: usize) -> usize {
        idx >> SHIFT
    }

    #[inline(always)]
    fn chunk_offset(idx: usize) -> usize {
        idx & (Self::SIZE - 1)
    }

    #[inline(always)]
    fn chunk_slice(&self, ci: usize) -> &[UnsafeCell<MaybeUninit<T>>] {
        let ptr = match self.installed_chunk(ci) {
            Some(ptr) => ptr,
            None => self.install_chunk(ci),
        };
        // Safety: `install_chunk` returns a `SIZE`-element chunk allocation.
        unsafe { std::slice::from_raw_parts(ptr, Self::SIZE) }
    }

    /// Grows the directory to cover `ci` and materialises its chunk.
    ///
    /// Runs under the growth lock: every slot store therefore happens in the
    /// live generation, and a reader that raced with a growth either sees the
    /// installed pointer through the copied slot or falls back here.
    #[cold]
    fn install_chunk(&self, ci: usize) -> *mut UnsafeCell<MaybeUninit<T>> {
        let mut state = self.state.lock();
        self.grow_locked(&mut state, ci);
        let present = state.current.slots[ci].load(Ordering::Acquire);
        if !present.is_null() {
            return present;
        }
        let chunk: Box<[UnsafeCell<MaybeUninit<T>>]> = (0..Self::SIZE)
            .map(|_| UnsafeCell::new(MaybeUninit::uninit()))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let ptr = chunk.as_ptr() as *mut UnsafeCell<MaybeUninit<T>>;
        state.chunks.push(chunk);
        state.current.slots[ci].store(ptr, Ordering::Release);
        ptr
    }

    /// Grows the live generation until it covers `ci`, holding `state`'s lock.
    fn grow_locked(&self, state: &mut DirState<T>, ci: usize) {
        assert!(ci < MAX_CHUNKS, "chunk index beyond the directory");
        let cap = state.current.slots.len();
        if ci < cap {
            return;
        }
        let mut new_cap = cap;
        while new_cap <= ci {
            new_cap = (new_cap * 2).min(MAX_CHUNKS);
        }
        let mut slots: Vec<AtomicPtr<UnsafeCell<MaybeUninit<T>>>> = Vec::with_capacity(new_cap);
        for slot in state.current.slots.iter() {
            slots.push(AtomicPtr::new(slot.load(Ordering::Relaxed)));
        }
        slots.resize_with(new_cap, || AtomicPtr::new(std::ptr::null_mut()));
        let dir = Box::new(ChunkDir {
            slots: slots.into_boxed_slice(),
        });
        let ptr: *const ChunkDir<T> = &*dir;
        let old = std::mem::replace(&mut state.current, dir);
        state.retired.push(old);
        self.dir.store(ptr as *mut ChunkDir<T>, Ordering::Release);
    }

    /// Atomically reserves `n` slots and returns the first index.
    ///
    /// The capacity check happens inside `fetch_update`, so a failed
    /// reservation leaves the counter untouched instead of poisoning every
    /// later allocation.
    #[allow(deprecated)] // `fetch_update` is the required check-then-advance form.
    pub fn reserve(&self, n: usize) -> usize {
        let mut start = 0usize;
        let updated = self
            .len
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
                match cur.checked_add(n) {
                    Some(end) if end <= Self::CAPACITY => {
                        start = cur;
                        Some(end)
                    }
                    _ => None,
                }
            });
        assert!(
            updated.is_ok(),
            "chunked arena exhausted ({} entries per chunk width)",
            Self::CAPACITY
        );
        start
    }

    /// Reserves `n` slots without crossing a 64K chunk boundary, so the range
    /// can later be viewed as one contiguous slice.
    ///
    /// A skip over the end of a chunk leaves uninitialised indices behind; the
    /// method is therefore only meaningful for `Copy` payloads (never for
    /// types with destructors).
    pub fn reserve_no_cross(&self, n: usize) -> usize {
        assert!(n <= Self::SIZE, "request larger than a chunk");
        loop {
            let cur = self.len.load(Ordering::Acquire);
            let off = cur & (Self::SIZE - 1);
            let start = if off + n > Self::SIZE {
                (cur | (Self::SIZE - 1)) + 1
            } else {
                cur
            };
            assert!(start + n <= Self::CAPACITY, "chunked arena exhausted");
            if self
                .len
                .compare_exchange_weak(cur, start + n, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                return start;
            }
        }
    }

    #[inline]
    pub fn set(&self, idx: usize, value: T) {
        let ci = Self::chunk_index(idx);
        let off = Self::chunk_offset(idx);
        let chunk = self.chunk_slice(ci);
        unsafe {
            chunk[off].get().write(MaybeUninit::new(value));
        }
    }

    /// Shared reference to an initialised element.
    ///
    /// The caller must only use indices whose writes were published (the same
    /// protocol as [`ChunkedVec::get`]).
    #[inline]
    pub fn get_ref(&self, idx: usize) -> &T {
        let ci = Self::chunk_index(idx);
        let off = Self::chunk_offset(idx);
        let ptr = self
            .installed_chunk(ci)
            .expect("read of an unallocated arena chunk");
        // Safety: the slot addresses a `SIZE`-element allocation and the
        // caller only reads indices whose write was published.
        unsafe { &*(*ptr.add(off)).get().cast::<T>() }
    }

    #[inline]
    pub fn get_slice(&self, start: usize, len: usize) -> &[T] {
        if len == 0 {
            return &[];
        }
        let ci = Self::chunk_index(start);
        let off = Self::chunk_offset(start);
        assert!(
            off + len <= Self::SIZE,
            "slice crosses a chunk boundary; use reserve_no_cross"
        );
        let ptr = self
            .installed_chunk(ci)
            .expect("read of an unallocated arena chunk");
        // Safety: as for `get_ref`; `off + len` stays inside the chunk.
        unsafe { std::slice::from_raw_parts(ptr.cast::<T>().add(off), len) }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len.load(Ordering::Acquire)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drops the initialised elements below `len()` (for owned payloads) and
    /// resets the append-only counter.
    fn drop_payload(&mut self) {
        if !std::mem::needs_drop::<T>() {
            return;
        }
        let len = *self.len.get_mut();
        let state = self.state.get_mut();
        for idx in 0..len {
            let ci = Self::chunk_index(idx);
            let off = Self::chunk_offset(idx);
            if let Some(slot) = state.current.slots.get(ci) {
                let ptr = slot.load(Ordering::Relaxed);
                if !ptr.is_null() {
                    unsafe {
                        (&mut *(*ptr.add(off)).get()).assume_init_drop();
                    }
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.drop_payload();
        *self.len.get_mut() = 0;
    }
}

impl<T, const SHIFT: usize> ChunkedVec<T, SHIFT> {
    /// Drops every initialised element and resets the length.
    ///
    /// Unlike [`ChunkedVec::clear`] this takes `&self`, so the caller must
    /// guarantee exclusive access (no other thread and no live reference may
    /// touch an index below the old length). Every index below `len()` must
    /// have been written exactly once, which holds for the arena side tables
    /// (they reserve one slot and immediately initialise it under a lock).
    pub fn clear_owned_shared(&self) {
        let len = self.len.load(Ordering::Acquire);
        if std::mem::needs_drop::<T>() {
            for idx in 0..len {
                let ci = Self::chunk_index(idx);
                let off = Self::chunk_offset(idx);
                if let Some(ptr) = self.installed_chunk(ci) {
                    // Safety: the caller guarantees exclusive access and that
                    // this index was initialised; it is dropped exactly once
                    // because the length is reset to zero afterwards.
                    unsafe {
                        std::ptr::drop_in_place((*ptr.add(off)).get().cast::<T>());
                    }
                }
            }
        }
        self.len.store(0, Ordering::Release);
    }
}

impl<T: Copy, const SHIFT: usize> ChunkedVec<T, SHIFT> {
    #[inline]
    pub fn get(&self, idx: usize) -> T {
        *self.get_ref(idx)
    }

    /// Resets the append-only length without dropping payloads.
    ///
    /// Only valid for `Copy` payloads (there are no destructors to run). The
    /// caller must also guarantee that no other thread or live handle still
    /// references an index below the old length.
    #[inline]
    pub fn reset_len(&self) {
        self.len.store(0, Ordering::Release);
    }

    #[inline]
    pub fn set_slice(&self, start: usize, values: &[T]) {
        let ci = Self::chunk_index(start);
        let off = Self::chunk_offset(start);
        assert!(
            off + values.len() <= Self::SIZE,
            "set_slice must not cross a chunk boundary"
        );
        let chunk = self.chunk_slice(ci);
        for (i, &v) in values.iter().enumerate() {
            unsafe {
                chunk[off + i].get().write(MaybeUninit::new(v));
            }
        }
    }
}

impl<T, const SHIFT: usize> Drop for ChunkedVec<T, SHIFT> {
    fn drop(&mut self) {
        self.drop_payload();
    }
}

impl<T, const SHIFT: usize> Default for ChunkedVec<T, SHIFT> {
    fn default() -> Self {
        Self::new()
    }
}

/// One region's storage: nodes, children, cold metadata, coefficients and the
/// sharded interning index.
pub struct RegionStorage {
    pub nodes: ChunkedVec<Node8, NODE_CHUNK_SHIFT>,
    pub children: ChunkedVec<ExprId, CHILDREN_CHUNK_SHIFT>,
    pub meta: ChunkedVec<NodeMeta, NODE_CHUNK_SHIFT>,
    pub coeffs: ChunkedVec<Coeff8, NODE_CHUNK_SHIFT>,
    /// Side table for [`Op::Ext`] nodes. Partitioned with the region: scratch
    /// entries are reclaimed by `reset_scratch`.
    pub ext: ChunkedVec<ExtNode, NODE_CHUNK_SHIFT>,
    pub index: ShardedIndex,
    /// Arbitrary-precision float side table. Values are owned (heap backed
    /// mantissas), so scratch entries are dropped by `reset_shared`.
    ///
    /// Appended after the hot fields so their offsets (and the cache layout
    /// of the interning fast path) are unchanged.
    pub bigfloats: ChunkedVec<BigFloat, NODE_CHUNK_SHIFT>,
    /// Content-hash index for deduplicating `bigfloats`.
    bigfloat_index: RwLock<BigFloatIndex>,
}

#[derive(Default)]
struct BigFloatIndex {
    map: std::collections::HashMap<u64, Vec<u32>>,
}

fn chunked_vec<T, const SHIFT: usize>(compact: bool) -> ChunkedVec<T, SHIFT> {
    if compact {
        ChunkedVec::new()
    } else {
        ChunkedVec::new_full()
    }
}

impl RegionStorage {
    pub fn new(shards: usize) -> Self {
        let compact = shards <= COMPACT_ARENA_SHARDS;
        Self {
            nodes: chunked_vec(compact),
            children: chunked_vec(compact),
            meta: chunked_vec(compact),
            coeffs: chunked_vec(compact),
            ext: chunked_vec(compact),
            // BigFloat leaves are rare; start with a single-slot directory
            // and let it grow on demand.
            bigfloats: ChunkedVec::with_dir(1),
            bigfloat_index: RwLock::new(BigFloatIndex::default()),
            index: ShardedIndex::new(shards),
        }
    }

    #[inline(always)]
    pub fn node(&self, idx: usize) -> Node8 {
        self.nodes.get(idx)
    }

    #[inline(always)]
    pub fn meta(&self, idx: usize) -> NodeMeta {
        self.meta.get(idx)
    }

    #[inline(always)]
    pub fn coeff(&self, idx: usize) -> Coeff8 {
        self.coeffs.get(idx)
    }

    /// Checked side-table read: malformed/non-ext nodes return `None` instead
    /// of reading an uninitialised slot.
    #[inline]
    pub fn ext_entry(&self, node: Node8) -> Option<ExtNode> {
        if node.op() != Op::Ext {
            return None;
        }
        let idx = node.payload as usize;
        if idx < self.ext.len() {
            Some(self.ext.get(idx))
        } else {
            None
        }
    }

    /// Child slice for a node. Wide nodes store their real length at
    /// `children[payload]`; `Ext` nodes store the offset in
    /// `ext.first_child`.
    #[inline]
    pub fn child_slice(&self, node: Node8) -> &[ExprId] {
        if node.arity == 0 {
            &[]
        } else if node.op() == Op::Ext {
            let Some(ext) = self.ext_entry(node) else {
                return &[];
            };
            let start = ext.first_child as usize;
            debug_assert!(node.arity != WIDE_ARITY, "ext nodes may not be wide");
            self.children.get_slice(start, node.arity as usize)
        } else if node.arity == WIDE_ARITY {
            let start = node.payload as usize;
            let len = self.children.get(start).0 as usize;
            self.children.get_slice(start + 1, len)
        } else if node.op() == Op::Fun && is_custom_fun_flags(node.flags) {
            // Custom functions store `[fun_sym_id, args...]`; only the args are
            // logical children.
            self.children
                .get_slice(node.payload as usize + 1, node.arity as usize)
        } else {
            self.children
                .get_slice(node.payload as usize, node.arity as usize)
        }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.children.clear();
        self.meta.clear();
        self.coeffs.clear();
        self.ext.clear();
        self.bigfloats.clear();
        self.bigfloat_index.write().map.clear();
        self.index.reset();
    }

    /// Interior-mutable reset of a region whose payloads are all `Copy`
    /// (only the scratch region qualifies). It performs no dropping and is
    /// O(shards), but the caller must guarantee exclusive access: no other
    /// thread and no live [`ExprId`] may reference an entry in this region.
    pub fn reset_shared(&self) {
        self.nodes.reset_len();
        self.children.reset_len();
        self.meta.reset_len();
        self.coeffs.reset_len();
        self.ext.reset_len();
        self.bigfloats.clear_owned_shared();
        self.bigfloat_index.write().map.clear();
        self.index.reset_shared();
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegionKind {
    Base,
    Scratch,
}

impl RegionKind {
    #[inline(always)]
    pub const fn is_scratch(self) -> bool {
        matches!(self, RegionKind::Scratch)
    }
}

/// Payload of an intern request.
#[derive(Clone, Copy)]
enum LeafPayload {
    None,
    Coeff(Coeff8),
    /// A leaf tag (symbol id or function kind) plus its content hash. The
    /// content hash is name based for symbols so it does not depend on the
    /// interning order.
    Tagged {
        value: u32,
        content: u64,
    },
    /// A user-defined function: `sym` is stored in the first child slot and
    /// `name_hash` participates in the content hash.
    CustomFun {
        sym: u32,
        name_hash: u64,
    },
}

pub struct Arena {
    pub base: RegionStorage,
    pub scratch: RegionStorage,
    pub symbols: SymbolTable,
    /// Process-wide monotonic identity, assigned once per logical arena.
    ///
    /// Base nodes are append-only and immutable for the lifetime of an
    /// `Arena`, so `(uid, 0, expr_id)` names a base node forever. A private
    /// arena that is reset gets a fresh `uid` so a reused base id can never
    /// alias a cache entry from its previous life.
    uid: u64,
    /// Bumped on every scratch reset. `(uid, scratch_epoch, expr_id)` names a
    /// scratch node within the current epoch, which makes cache keys immune to
    /// scratch-id reuse (`reset_scratch` / `reset_shared`).
    scratch_epoch: AtomicU64,
    /// Big values referenced by nodes in the base region.
    pub base_big: BigArena,
    /// Big values referenced by nodes in the scratch region; reclaimed by
    /// `reset_scratch`.
    pub scratch_big: BigArena,
    /// Content-hash memo for Scratch -> Base big-coefficient promotion.
    ///
    /// `BigArena` never deduplicates, so re-promoting the same temporary
    /// coefficient (for example the same expanded polynomial on every
    /// `simplify` call) would append a fresh `BigVal` to `base_big` each time
    /// and break the `Δbase_big == 0` contract. Values are content-hashed with
    /// the *source* arena and compared through `content_eq_with`; the memo is
    /// cleared whenever `base_big` is cleared.
    promote_memo: Mutex<std::collections::HashMap<u64, Vec<Coeff8>>>,
    /// Number of threads currently holding a top-level [`ScratchScope`] on
    /// this arena. Guarded by a mutex so a last-exit reset cannot race a new
    /// entrant that is about to intern scratch nodes.
    scratch_users: Mutex<usize>,
    /// Set once any `ExtKind::Float` leaf has been interned. `Add`/`Mul` read
    /// it with a relaxed load and skip the float-folding scan entirely until a
    /// float exists, keeping the exact hot path unchanged.
    pub(crate) has_float: AtomicBool,
    /// Set once any non-finite constant (`oo`, `-oo`, `nan`, `zoo`) exists.
    /// The infinity scanning in `Add`/`Mul` is gated on this relaxed load so
    /// arenas that never mention infinities keep the original fast path.
    pub(crate) has_non_finite: AtomicBool,
    hasher_state: FixedState,
}

/// Reusable promotion workspace. Scratch indices are dense `0..scratch_len`,
/// so the memo is a flat `Vec<u32>` with `u32::MAX` as the "absent" sentinel
/// instead of a `HashMap`. Only the entries touched by the current promotion
/// are reset, keeping the call `O(|subgraph|)` and allocation-free after
/// warmup.
#[derive(Default)]
struct PromoteScratch {
    map: Vec<u32>,
    touched: Vec<u32>,
    stack: Vec<PromoteTask>,
    children: Vec<ExprId>,
}

#[derive(Clone, Copy)]
enum PromoteTask {
    Visit(ExprId),
    Finish(ExprId),
}

thread_local! {
    static PROMOTE_MEMO: RefCell<PromoteScratch> = const {
        RefCell::new(PromoteScratch {
            map: Vec::new(),
            touched: Vec::new(),
            stack: Vec::new(),
            children: Vec::new(),
        })
    };
}

impl PromoteScratch {
    #[inline]
    fn take() -> Self {
        PROMOTE_MEMO.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
    }

    /// Clears the memo entries touched by this call and returns the buffers to
    /// the thread-local slot. If this frame unwinds instead, the scratch is
    /// dropped (never recycled), so stale memo entries can never leak into a
    /// later promotion.
    fn recycle(mut self) {
        for &idx in self.touched.iter() {
            self.map[idx as usize] = u32::MAX;
        }
        self.touched.clear();
        self.stack.clear();
        self.children.clear();
        PROMOTE_MEMO.with(|cell| *cell.borrow_mut() = self);
    }

    #[inline]
    fn get(&self, index: usize) -> Option<ExprId> {
        match self.map.get(index) {
            Some(&v) if v != u32::MAX => Some(ExprId(v)),
            _ => None,
        }
    }

    #[inline]
    fn insert(&mut self, index: usize, id: ExprId) {
        self.map[index] = id.0;
        self.touched.push(index as u32);
    }
}

impl Default for Arena {
    fn default() -> Self {
        Self::new(16)
    }
}

impl Arena {
    /// Deterministic seed: "ZYM_CAS0".
    pub const DETERMINISTIC_SEED: u64 = 0x5A59_4D5F_4341_5330;

    pub fn new(num_shards: usize) -> Self {
        let arena = Self {
            base: RegionStorage::new(num_shards),
            scratch: RegionStorage::new(num_shards),
            symbols: SymbolTable::new(),
            uid: next_arena_uid(),
            scratch_epoch: AtomicU64::new(0),
            base_big: BigArena::new(),
            scratch_big: BigArena::new_scratch(),
            promote_memo: Mutex::new(std::collections::HashMap::new()),
            scratch_users: Mutex::new(0),
            has_float: AtomicBool::new(false),
            has_non_finite: AtomicBool::new(false),
            hasher_state: FixedState::with_seed(Self::DETERMINISTIC_SEED),
        };
        let zero = arena.intern_int(RegionKind::Base, Coeff8::ZERO);
        let one = arena.intern_int(RegionKind::Base, Coeff8::ONE);
        debug_assert_eq!(zero, ExprId::ZERO);
        debug_assert_eq!(one, ExprId::ONE);
        arena
    }

    /// Whether both regions can still accept at least `min_nodes` new nodes.
    ///
    /// Long-running entry points (`expand`, `groebner`, symbolic solves) use
    /// this to fail gracefully with an exhausted-capacity error instead of
    /// hitting the `chunked arena exhausted` panic deep inside interning. The
    /// hot `intern_raw` path itself is untouched.
    #[inline]
    pub fn has_headroom(&self, min_nodes: usize) -> bool {
        let cap = ChunkedVec::<Node8, NODE_CHUNK_SHIFT>::CAPACITY;
        self.base.nodes.len().saturating_add(min_nodes) <= cap
            && self.scratch.nodes.len().saturating_add(min_nodes) <= cap
    }

    #[inline(always)]
    pub fn region(&self, kind: RegionKind) -> &RegionStorage {
        match kind {
            RegionKind::Base => &self.base,
            RegionKind::Scratch => &self.scratch,
        }
    }

    /// Process-wide monotonic identity of this logical arena.
    ///
    /// Combined with a base `ExprId` this names an immutable node forever;
    /// combined with [`Arena::scratch_epoch`] and a scratch `ExprId` it names
    /// a scratch node within the current scratch generation. Fingerprint
    /// caches key on both so scratch-id reuse can never alias a stale entry.
    #[inline(always)]
    pub fn uid(&self) -> u64 {
        self.uid
    }

    /// Current scratch generation; incremented by every scratch reset.
    #[inline(always)]
    pub fn scratch_epoch(&self) -> u64 {
        self.scratch_epoch.load(Ordering::Relaxed)
    }

    #[inline(always)]
    fn make_id(kind: RegionKind, id: u32) -> ExprId {
        match kind {
            RegionKind::Base => ExprId::new_base(id),
            RegionKind::Scratch => ExprId::new_scratch(id),
        }
    }

    #[inline(always)]
    fn region_of(&self, id: ExprId) -> &RegionStorage {
        if id.is_scratch() {
            &self.scratch
        } else {
            &self.base
        }
    }

    #[inline(always)]
    pub fn big_for(&self, kind: RegionKind) -> &BigArena {
        match kind {
            RegionKind::Base => &self.base_big,
            RegionKind::Scratch => &self.scratch_big,
        }
    }

    #[inline(always)]
    pub fn big_of_coeff(&self, c: Coeff8) -> &BigArena {
        if c.is_scratch_big() {
            &self.scratch_big
        } else {
            &self.base_big
        }
    }

    /// Deep-copies the expression DAG `id` from `src` into this arena's
    /// `kind` region. Symbols are translated by name and big coefficients are
    /// copied into this arena, so the result is independent of `src`.
    ///
    /// Returns `None` when a node cannot be reproduced (unknown function or a
    /// malformed extension record); callers should then fall back to working
    /// in `src`.
    pub fn copy_expr_from(&self, src: &Arena, id: ExprId, kind: RegionKind) -> Option<ExprId> {
        let mut memo: hashbrown::HashMap<ExprId, ExprId> = hashbrown::HashMap::new();
        self.copy_expr_inner(src, id, kind, &mut memo, 0)
    }

    fn copy_expr_inner(
        &self,
        src: &Arena,
        id: ExprId,
        kind: RegionKind,
        memo: &mut hashbrown::HashMap<ExprId, ExprId>,
        depth: usize,
    ) -> Option<ExprId> {
        if let Some(&v) = memo.get(&id) {
            return Some(v);
        }
        if depth > crate::visitor::MAX_EXPR_DEPTH as usize {
            return None;
        }
        let node = src.node(id);
        let copy_coeff = |c: Coeff8| -> Option<Coeff8> {
            if !c.is_big() {
                return Some(c);
            }
            let v = src.big_of_coeff(c).get(c.big_id()?).as_ref().clone();
            Some(Coeff8::demote(v, self.big_for(kind)))
        };
        let copy_children = |memo: &mut hashbrown::HashMap<ExprId, ExprId>| {
            let mut kids = Vec::with_capacity(src.children_of(id).len());
            for &c in src.children_of(id) {
                kids.push(self.copy_expr_inner(src, c, kind, memo, depth + 1)?);
            }
            Some(kids)
        };
        let out = match src.op(id) {
            Op::Zero => self.intern_int(kind, Coeff8::ZERO),
            Op::Int | Op::Rat => self.intern_int(kind, copy_coeff(src.coeff_of(id)?)?),
            Op::Sym => {
                let data = src.symbols.get(SymbolId(node.payload));
                let sym = self.symbols.intern_with_attrs(&data.name, data.attrs);
                self.intern_sym(kind, sym)
            }
            Op::Add => {
                let kids = copy_children(memo)?;
                self.add(kind, &kids)
            }
            Op::Mul => {
                let kids = copy_children(memo)?;
                self.mul(kind, &kids)
            }
            Op::Pow => {
                let kids = copy_children(memo)?;
                if kids.len() != 2 {
                    return None;
                }
                self.pow(kind, kids[0], kids[1])
            }
            Op::Fun => {
                let kids = copy_children(memo)?;
                if let Some(fk) = src.fun_kind(id) {
                    self.fun(kind, fk, &kids)
                } else if let Some(sym) = src.fun_custom_symbol(id) {
                    let data = src.symbols.get(sym);
                    let s2 = self.symbols.intern_with_attrs(&data.name, data.attrs);
                    self.intern_custom_fun(kind, s2, &kids)
                } else {
                    return None;
                }
            }
            Op::Ext => {
                let ext = src.ext_of(id)?;
                if ext.kind == ExtKind::BigFloat {
                    let bf = src.bigfloat_of(id)?.clone();
                    self.bigfloat(kind, bf)
                } else {
                    let kids = copy_children(memo)?;
                    self.intern_ext(kind, ext, &kids)
                }
            }
        };
        memo.insert(id, out);
        Some(out)
    }

    /// Returns `c` tagged for `kind`, copying a big value across arenas if it
    /// currently lives in the other region. Inline coefficients pass through.
    pub fn coeff_for(&self, kind: RegionKind, c: Coeff8) -> Coeff8 {
        if !c.is_big() || c.is_scratch_big() == kind.is_scratch() {
            return c;
        }
        let src = self.big_of_coeff(c);
        let dst = self.big_for(kind);
        // Promoting a temporary value into Base must not append a duplicate
        // `BigVal` on every rewrite. Hash the content through the source arena
        // (the hash is region independent) and reuse an equal Base coefficient
        // when one was promoted before.
        if kind == RegionKind::Base {
            let hash = c.hash_content(src);
            let mut memo = self.promote_memo.lock();
            if let Some(list) = memo.get(&hash) {
                for &existing in list {
                    if c.content_eq_with(src, existing, dst) {
                        return existing;
                    }
                }
            }
            let v = src
                .get(c.big_id().expect("big coefficient"))
                .as_ref()
                .clone();
            let out = Coeff8::demote(v, dst);
            memo.entry(hash).or_default().push(out);
            return out;
        }
        let v = src
            .get(c.big_id().expect("big coefficient"))
            .as_ref()
            .clone();
        Coeff8::demote(v, dst)
    }

    /// Content hash that dispatches to the arena named by the coefficient's
    /// region tag.
    #[inline]
    pub fn coeff_hash(&self, c: Coeff8) -> u64 {
        c.hash_content(self.big_of_coeff(c))
    }

    /// Cross-region content equality.
    #[inline]
    pub fn coeff_eq(&self, a: Coeff8, b: Coeff8) -> bool {
        a.content_eq_with(self.big_of_coeff(a), b, self.big_of_coeff(b))
    }

    /// Cross-region content ordering.
    #[inline]
    pub fn coeff_cmp(&self, a: Coeff8, b: Coeff8) -> std::cmp::Ordering {
        a.cmp_content_with(self.big_of_coeff(a), b, self.big_of_coeff(b))
    }

    #[inline]
    pub fn coeff_add(&self, kind: RegionKind, a: Coeff8, b: Coeff8) -> Coeff8 {
        let a = self.coeff_for(kind, a);
        let b = self.coeff_for(kind, b);
        a.add(b, self.big_for(kind))
    }

    #[inline]
    pub fn coeff_sub(&self, kind: RegionKind, a: Coeff8, b: Coeff8) -> Coeff8 {
        let a = self.coeff_for(kind, a);
        let b = self.coeff_for(kind, b);
        a.sub(b, self.big_for(kind))
    }

    #[inline]
    pub fn coeff_mul(&self, kind: RegionKind, a: Coeff8, b: Coeff8) -> Coeff8 {
        let a = self.coeff_for(kind, a);
        let b = self.coeff_for(kind, b);
        a.mul(b, self.big_for(kind))
    }

    #[inline]
    pub fn coeff_div(&self, kind: RegionKind, a: Coeff8, b: Coeff8) -> Option<Coeff8> {
        let a = self.coeff_for(kind, a);
        let b = self.coeff_for(kind, b);
        a.div(b, self.big_for(kind))
    }

    #[inline]
    pub fn coeff_neg(&self, kind: RegionKind, c: Coeff8) -> Coeff8 {
        let c = self.coeff_for(kind, c);
        c.neg(self.big_for(kind))
    }

    #[inline]
    pub fn coeff_is_zero(&self, kind: RegionKind, c: Coeff8) -> bool {
        let c = self.coeff_for(kind, c);
        c.is_zero(self.big_for(kind))
    }

    #[inline]
    pub fn coeff_is_one(&self, kind: RegionKind, c: Coeff8) -> bool {
        let c = self.coeff_for(kind, c);
        c.is_one(self.big_for(kind))
    }

    #[inline]
    pub fn coeff_is_integer(&self, kind: RegionKind, c: Coeff8) -> bool {
        let c = self.coeff_for(kind, c);
        c.is_integer(self.big_for(kind))
    }

    #[inline]
    pub fn coeff_is_negative(&self, kind: RegionKind, c: Coeff8) -> bool {
        let c = self.coeff_for(kind, c);
        c.is_negative(self.big_for(kind))
    }

    #[inline]
    pub fn coeff_is_positive(&self, kind: RegionKind, c: Coeff8) -> bool {
        let c = self.coeff_for(kind, c);
        c.is_positive(self.big_for(kind))
    }

    #[inline]
    pub fn coeff_to_i64(&self, kind: RegionKind, c: Coeff8) -> Option<i64> {
        let c = self.coeff_for(kind, c);
        c.to_i64(self.big_for(kind))
    }

    #[inline]
    pub fn coeff_to_string(&self, c: Coeff8) -> String {
        c.to_string_value(self.big_of_coeff(c))
    }

    #[inline(always)]
    pub fn node(&self, id: ExprId) -> Node8 {
        self.region_of(id).nodes.get(id.index())
    }

    #[inline(always)]
    pub fn meta(&self, id: ExprId) -> NodeMeta {
        self.region_of(id).meta.get(id.index())
    }

    #[inline(always)]
    pub fn op(&self, id: ExprId) -> Op {
        self.node(id).op()
    }

    #[inline]
    pub fn fun_kind(&self, id: ExprId) -> Option<FunKind> {
        let n = self.node(id);
        if n.op() == Op::Fun {
            fun_kind_from_flags(n.flags)
        } else {
            None
        }
    }

    /// Alias for [`Arena::children_of`] used by the architecture spec.
    #[inline(always)]
    pub fn children(&self, id: ExprId) -> &[ExprId] {
        self.children_of(id)
    }

    /// Logical children of `id`. For a custom function this is `[args...]`
    /// only; the leading function-symbol entry exists in physical storage but
    /// is not part of the logical child view.
    #[inline(always)]
    pub fn children_of(&self, id: ExprId) -> &[ExprId] {
        let r = self.region_of(id);
        r.child_slice(r.nodes.get(id.index()))
    }

    #[inline]
    pub fn coeff_of(&self, id: ExprId) -> Option<Coeff8> {
        let n = self.node(id);
        match n.op() {
            Op::Zero | Op::Int | Op::Rat => Some(self.region_of(id).coeffs.get(n.payload as usize)),
            _ => None,
        }
    }

    /// Side-table record for an `Op::Ext` node.
    #[inline]
    pub fn ext_of(&self, id: ExprId) -> Option<ExtNode> {
        self.region_of(id).ext_entry(self.node(id))
    }

    /// Constant identifier for an `ExtKind::Const` node.
    #[inline]
    pub fn const_id(&self, id: ExprId) -> Option<crate::node::ConstId> {
        self.ext_of(id)?.const_id()
    }

    /// Whether `id` is an arbitrary-precision float leaf.
    #[inline]
    pub fn is_bigfloat(&self, id: ExprId) -> bool {
        matches!(self.ext_of(id), Some(e) if e.kind == ExtKind::BigFloat)
    }

    /// Value of an `ExtKind::BigFloat` leaf.
    #[inline]
    pub fn bigfloat_of(&self, id: ExprId) -> Option<&BigFloat> {
        let ext = self.ext_of(id)?;
        if ext.kind != ExtKind::BigFloat {
            return None;
        }
        let region = self.region_of(id);
        let idx = ext.aux_lo as usize;
        if idx < region.bigfloats.len() {
            Some(region.bigfloats.get_ref(idx))
        } else {
            None
        }
    }

    /// Interns an arbitrary-precision float leaf.
    ///
    /// Non-finite values canonicalize to the corresponding mathematical
    /// constant and exact zero to the ordinary `f64` zero leaf (matching
    /// [`Arena::float`]). Finite non-zero values are deduplicated by exact
    /// `(val, prec)` content, so repeated conversions never grow the side
    /// table.
    pub fn bigfloat(&self, kind: RegionKind, bf: BigFloat) -> ExprId {
        match &bf.val {
            crate::mp::BigFloatVal::NaN => {
                return self.const_in_region(kind, crate::node::ConstId::NaN)
            }
            crate::mp::BigFloatVal::Inf => {
                return self.const_in_region(kind, crate::node::ConstId::Infinity)
            }
            crate::mp::BigFloatVal::NegInf => {
                return self.const_in_region(kind, crate::node::ConstId::NegInfinity)
            }
            crate::mp::BigFloatVal::Zero => return self.float(kind, 0.0),
            crate::mp::BigFloatVal::Finite { .. } => {}
        }
        let hash = bf.content_hash();
        let prec = bf.prec;
        let region = self.region(kind);
        let idx = {
            let mut index = region.bigfloat_index.write();
            let found = index.map.get(&hash).and_then(|ids| {
                ids.iter()
                    .copied()
                    .find(|&i| region.bigfloats.get_ref(i as usize) == &bf)
            });
            match found {
                Some(i) => i,
                None => {
                    let i = region.bigfloats.reserve(1);
                    region.bigfloats.set(i, bf);
                    index.map.entry(hash).or_default().push(i as u32);
                    i as u32
                }
            }
        };
        self.intern_ext(kind, ExtNode::new(ExtKind::BigFloat, 0, idx, prec), &[])
    }

    /// Registers a symbol and returns its name-based content hash.
    ///
    /// Takes `&self`: registration appends to the lock-free-readable symbol
    /// store and is safe from multiple threads sharing one `Arena`.
    pub fn symbol(&self, name: &str) -> SymbolId {
        self.symbols.intern(name)
    }

    /// Registers a symbol with immutable attribute bits via `&self`.
    pub fn symbol_with_attrs(&self, name: &str, attrs: u32) -> SymbolId {
        self.symbols.intern_with_attrs(name, attrs)
    }

    // ------------------------------------------------------------------
    // Hashing
    // ------------------------------------------------------------------

    #[inline]
    fn hash_leaf(&self, op: Op, flags: u8, content: u64) -> u64 {
        let mut h = self.hasher_state.build_hasher();
        h.write_u8(0x4C); // leaf domain
        h.write_u8(op as u8);
        h.write_u8(flags);
        h.write_u64(content);
        h.finish()
    }

    #[inline]
    fn hash_compound<I: Iterator<Item = u64>>(
        &self,
        op: Op,
        flags: u8,
        arity: usize,
        child_hashes: I,
    ) -> u64 {
        let mut h = self.hasher_state.build_hasher();
        h.write_u8(0x43); // compound domain
        h.write_u8(op as u8);
        h.write_u8(flags);
        h.write_u64(arity as u64);
        for ch in child_hashes {
            h.write_u64(ch);
        }
        h.finish()
    }

    #[inline]
    fn hash_custom_fun<I: Iterator<Item = u64>>(
        &self,
        flags: u8,
        name_hash: u64,
        arity: usize,
        child_hashes: I,
    ) -> u64 {
        let mut h = self.hasher_state.build_hasher();
        h.write_u8(0x55); // user function domain
        h.write_u8(Op::Fun as u8);
        h.write_u8(flags);
        h.write_u64(name_hash);
        h.write_u64(arity as u64);
        for ch in child_hashes {
            h.write_u64(ch);
        }
        h.finish()
    }

    /// Content hash of an extension node from its [`ExtNode::content_key`].
    #[inline]
    fn hash_ext_keyed<I: Iterator<Item = u64>>(
        &self,
        flags: u8,
        key: u64,
        arity: usize,
        child_hashes: I,
    ) -> u64 {
        let mut h = self.hasher_state.build_hasher();
        h.write_u8(0x45); // extension domain
        h.write_u8(Op::Ext as u8);
        h.write_u8(flags);
        h.write_u64(key);
        h.write_u64(arity as u64);
        for ch in child_hashes {
            h.write_u64(ch);
        }
        h.finish()
    }

    /// Content hash of an [`ExtNode`]. `first_child` (a storage offset) is
    /// deliberately excluded so independent arenas agree.
    #[inline]
    fn hash_ext<I: Iterator<Item = u64>>(
        &self,
        flags: u8,
        ext: &ExtNode,
        arity: usize,
        child_hashes: I,
    ) -> u64 {
        self.hash_ext_keyed(flags, ext.content_key(), arity, child_hashes)
    }

    /// Public determinism helper for extension nodes: hashes
    /// `(kind, sub, aux_lo, aux_hi, flag byte, child hashes)`.
    pub fn compute_ext_hash64(&self, flags: u8, ext: &ExtNode, children: &[ExprId]) -> u64 {
        self.compute_hash64(Op::Ext, flags, ext.content_key(), children)
    }

    /// Public content-hash helper mirroring the Phase 1 skeleton: leaves hash
    /// their payload, composites hash their child `hash64` values.
    ///
    /// `Op::Ext` nodes must use [`Arena::compute_ext_hash64`] instead, since
    /// their side-table record participates in the hash.
    pub fn compute_hash64(&self, op: Op, flags: u8, leaf_payload: u64, children: &[ExprId]) -> u64 {
        if op == Op::Ext {
            // `leaf_payload` is the extension record's `content_key`, which
            // folds kind/sub/aux_lo/aux_hi into the hash.
            self.hash_ext_keyed(
                flags,
                leaf_payload,
                children.len(),
                children.iter().map(|&c| self.meta(c).hash64),
            )
        } else if is_custom_fun_flags(flags) {
            self.hash_custom_fun(
                flags,
                leaf_payload,
                children.len(),
                children.iter().map(|&c| self.meta(c).hash64),
            )
        } else if children.is_empty() {
            self.hash_leaf(op, flags, leaf_payload)
        } else {
            self.hash_compound(
                op,
                flags,
                children.len(),
                children.iter().map(|&c| self.meta(c).hash64),
            )
        }
    }

    /// Hash of a coefficient-free *body* used to sort terms inside `Add`.
    /// `op` is the body operator (and `arity`/hashes describe the body items).
    pub fn hash_body<I: Iterator<Item = u64>>(
        &self,
        op: Op,
        flags: u8,
        arity: usize,
        child_hashes: I,
    ) -> u64 {
        self.hash_compound(op, flags, arity, child_hashes)
    }

    // ------------------------------------------------------------------
    // Interning
    // ------------------------------------------------------------------

    pub fn intern_int(&self, kind: RegionKind, coeff: Coeff8) -> ExprId {
        let coeff = self.coeff_for(kind, coeff);
        let big = self.big_for(kind);
        let op = if coeff.is_zero(big) {
            // Fast path: only inline zero can reach here in practice.
            Op::Zero
        } else if coeff.is_integer(big) {
            Op::Int
        } else {
            Op::Rat
        };
        self.intern_raw(
            kind,
            op,
            NodeFlags::EXACT,
            LeafPayload::Coeff(coeff),
            &[],
            None,
        )
    }

    pub fn intern_sym(&self, kind: RegionKind, sym: SymbolId) -> ExprId {
        self.intern_raw(
            kind,
            Op::Sym,
            NodeFlags::EXACT,
            LeafPayload::Tagged {
                value: sym.0,
                content: self.symbols.hash64(sym),
            },
            &[],
            None,
        )
    }

    pub fn intern_fun(&self, kind: RegionKind, f: FunKind, args: &[ExprId]) -> ExprId {
        self.intern_raw(kind, Op::Fun, fun_flags(f), LeafPayload::None, args, None)
    }

    /// Interns a user-defined function. The function name is a symbol.
    ///
    /// Physical storage is `[ExprId(fun_sym_id), args...]` behind `payload`
    /// (`Node8` stays 8 bytes and function names are unbounded), while the
    /// logical [`Arena::children_of`] view for this node is `[args...]` only.
    /// Callers rebuilding a custom function must therefore pass the logical
    /// children directly; the constructor re-adds the function symbol.
    pub fn intern_custom_fun(&self, kind: RegionKind, func: SymbolId, args: &[ExprId]) -> ExprId {
        assert!(
            args.len() < WIDE_ARITY as usize,
            "custom functions are limited to {} arguments",
            WIDE_ARITY
        );
        self.intern_raw(
            kind,
            Op::Fun,
            custom_fun_flags(),
            LeafPayload::CustomFun {
                sym: func.0,
                name_hash: self.symbols.hash64(func),
            },
            args,
            None,
        )
    }

    /// Returns the symbol naming a custom function node.
    pub fn fun_custom_symbol(&self, id: ExprId) -> Option<SymbolId> {
        let n = self.node(id);
        if n.op() == Op::Fun && is_custom_fun_flags(n.flags) {
            Some(SymbolId(
                self.region_of(id).children.get(n.payload as usize).0,
            ))
        } else {
            None
        }
    }

    /// Interns an [`Op::Ext`] node.
    ///
    /// `ext.first_child` is ignored; the children are stored contiguously in
    /// the region's children stream and the stored record receives the real
    /// offset. Ext nodes are limited to `WIDE_ARITY - 1` children.
    pub fn intern_ext(&self, kind: RegionKind, ext: ExtNode, children: &[ExprId]) -> ExprId {
        let arity = children.len();
        assert!(
            arity < WIDE_ARITY as usize,
            "extension nodes are limited to {} children",
            WIDE_ARITY - 1
        );
        let mut ext = ext;
        ext._pad = 0;
        ext.first_child = 0;
        if matches!(ext.kind, ExtKind::Float | ExtKind::BigFloat) {
            self.has_float.store(true, Ordering::Relaxed);
        }
        let flags = ext_flags(ext.kind);
        let region = self.region(kind);
        // BigFloat leaves hash by value, not by side-table index, so the same
        // number has the same canonical hash in Base and Scratch (and in two
        // independent arenas), exactly like big coefficient leaves.
        let hash64 = if ext.kind == ExtKind::BigFloat {
            let key = if (ext.aux_lo as usize) < region.bigfloats.len() {
                region.bigfloats.get_ref(ext.aux_lo as usize).content_hash()
            } else {
                ext.content_key()
            };
            self.hash_ext_keyed(
                flags,
                key,
                arity,
                children.iter().map(|&c| self.meta(c).hash64),
            )
        } else {
            self.hash_ext(
                flags,
                &ext,
                arity,
                children.iter().map(|&c| self.meta(c).hash64),
            )
        };
        let h32 = hash64 as u32;
        let th = ShardedIndex::slot_hash(h32);
        let shard = region.index.shard_for(hash64);
        let matches =
            |s: &Slot8| s.hash32 == h32 && self.ext_slot_matches(region, s.id, &ext, children);

        {
            let table = shard.table.read();
            if let Some(slot) = table.find(th, matches) {
                return Self::make_id(kind, slot.id);
            }
        }
        let mut table = shard.table.write();
        if let Some(slot) = table.find(th, matches) {
            return Self::make_id(kind, slot.id);
        }

        let first_child = if arity == 0 {
            0
        } else {
            let start = region.children.reserve_no_cross(arity);
            region.children.set_slice(start, children);
            start as u32
        };
        ext.first_child = first_child;
        let ext_idx = region.ext.reserve(1);
        region.ext.set(ext_idx, ext);

        let mut feat = FeatFlags::HAS_EXT | ext_kind_feat(ext.kind);
        let mut n_trig: u32 = 0;
        let mut n_ops: u32 = ext_ops(ext.kind);
        for &c in children {
            let m = self.meta(c);
            feat |= m.feat_mask;
            n_trig += m.n_trig as u32;
            n_ops = n_ops.saturating_add(m.n_ops as u32);
        }
        let meta = NodeMeta {
            hash64,
            feat_mask: feat,
            n_trig: n_trig.min(u16::MAX as u32) as u16,
            n_ops: n_ops.min(u16::MAX as u32) as u16,
        };
        let node = Node8 {
            payload: ext_idx as u32,
            arity: arity as u16,
            flags,
            op: Op::Ext as u8,
        };
        let id = region.nodes.reserve(1) as u32;
        region.nodes.set(id as usize, node);
        region.meta.set(id as usize, meta);
        table.insert_unique(th, Slot8 { id, hash32: h32 }, |s| {
            ShardedIndex::slot_hash(s.hash32)
        });
        Self::make_id(kind, id)
    }

    fn ext_slot_matches(
        &self,
        region: &RegionStorage,
        id: u32,
        ext: &ExtNode,
        children: &[ExprId],
    ) -> bool {
        let n = region.nodes.get(id as usize);
        if n.op() != Op::Ext || n.flags != ext_flags(ext.kind) {
            return false;
        }
        let stored = region.ext.get(n.payload as usize);
        if !stored.content_eq(*ext) {
            return false;
        }
        let existing = region.child_slice(n);
        existing.len() == children.len() && existing == children
    }

    /// Generic node interning, recomputing metadata from content.
    ///
    /// `Op::Ext` nodes must use [`Arena::intern_ext`] so their side-table
    /// record participates in the content hash.
    pub fn intern_node(&self, kind: RegionKind, op: Op, flags: u8, children: &[ExprId]) -> ExprId {
        self.intern_raw(kind, op, flags, LeafPayload::None, children, None)
    }

    /// Interns a node with precomputed metadata (used by `promote_to_base`).
    ///
    /// `Op::Ext` nodes must use [`Arena::intern_ext`].
    pub fn intern_node_with_meta(
        &self,
        kind: RegionKind,
        op: Op,
        flags: u8,
        children: &[ExprId],
        meta: NodeMeta,
    ) -> ExprId {
        self.intern_raw(kind, op, flags, LeafPayload::None, children, Some(meta))
    }

    fn intern_raw(
        &self,
        kind: RegionKind,
        op: Op,
        flags: u8,
        leaf: LeafPayload,
        children: &[ExprId],
        precomputed_meta: Option<NodeMeta>,
    ) -> ExprId {
        let leaf = match leaf {
            LeafPayload::Coeff(c) => LeafPayload::Coeff(self.coeff_for(kind, c)),
            other => other,
        };
        let big = self.big_for(kind);
        let region = self.region(kind);
        let arity = children.len();

        let leaf_content: Option<u64> = match leaf {
            LeafPayload::Coeff(c) => Some(c.hash_content(big)),
            LeafPayload::Tagged { content, .. } => Some(content),
            LeafPayload::CustomFun { .. } => None,
            LeafPayload::None => None,
        };

        let hash64 = match precomputed_meta {
            Some(m) => m.hash64,
            None => match leaf {
                LeafPayload::CustomFun { name_hash, .. } => self.hash_custom_fun(
                    flags,
                    name_hash,
                    arity,
                    children.iter().map(|&c| self.meta(c).hash64),
                ),
                _ => match leaf_content {
                    Some(content) => self.hash_leaf(op, flags, content),
                    None => self.hash_compound(
                        op,
                        flags,
                        arity,
                        children.iter().map(|&c| self.meta(c).hash64),
                    ),
                },
            },
        };

        let h32 = hash64 as u32;
        let th = ShardedIndex::slot_hash(h32);
        let shard = region.index.shard_for(hash64);

        {
            let table = shard.table.read();
            if let Some(slot) = table.find(th, |s| {
                s.hash32 == h32 && self.slot_matches(region, big, s.id, op, flags, leaf, children)
            }) {
                return Self::make_id(kind, slot.id);
            }
        }

        let mut table = shard.table.write();
        if let Some(slot) = table.find(th, |s| {
            s.hash32 == h32 && self.slot_matches(region, big, s.id, op, flags, leaf, children)
        }) {
            return Self::make_id(kind, slot.id);
        }

        let meta = match precomputed_meta {
            Some(m) => m,
            None => {
                let mut m = self.compute_meta(op, flags, arity, leaf, children, big);
                m.hash64 = hash64;
                m
            }
        };

        // Miss: materialize payload, node and metadata.
        let payload: u32 = match leaf {
            LeafPayload::Coeff(c) => {
                let idx = region.coeffs.reserve(1);
                region.coeffs.set(idx, c);
                idx as u32
            }
            LeafPayload::Tagged { value, .. } => value,
            LeafPayload::CustomFun { sym, .. } => {
                assert!(
                    arity < WIDE_ARITY as usize,
                    "custom functions are limited to {} arguments",
                    WIDE_ARITY
                );
                let start = region.children.reserve_no_cross(arity + 1);
                region.children.set(start, ExprId(sym));
                region.children.set_slice(start + 1, children);
                start as u32
            }
            LeafPayload::None => {
                if arity == 0 {
                    0
                } else {
                    let wide = arity >= WIDE_ARITY as usize;
                    let total = if wide { arity + 1 } else { arity };
                    let start = region.children.reserve_no_cross(total);
                    if wide {
                        region.children.set(start, ExprId(arity as u32));
                        region.children.set_slice(start + 1, children);
                    } else {
                        region.children.set_slice(start, children);
                    }
                    start as u32
                }
            }
        };

        let arity_field = if arity == 0 {
            0
        } else if arity >= WIDE_ARITY as usize {
            WIDE_ARITY
        } else {
            arity as u16
        };

        let node = Node8 {
            payload,
            arity: arity_field,
            flags,
            op: op as u8,
        };

        let id = region.nodes.reserve(1) as u32;
        region.nodes.set(id as usize, node);
        region.meta.set(id as usize, meta);
        table.insert_unique(th, Slot8 { id, hash32: h32 }, |s| {
            ShardedIndex::slot_hash(s.hash32)
        });

        Self::make_id(kind, id)
    }

    fn slot_matches(
        &self,
        region: &RegionStorage,
        big: &BigArena,
        id: u32,
        op: Op,
        flags: u8,
        leaf: LeafPayload,
        children: &[ExprId],
    ) -> bool {
        let n = region.nodes.get(id as usize);
        if n.op() != op || n.flags != flags {
            return false;
        }
        match leaf {
            LeafPayload::Coeff(c) => {
                let existing = region.coeffs.get(n.payload as usize);
                if !existing.content_eq(c, big) {
                    return false;
                }
            }
            LeafPayload::Tagged { value, .. } => {
                if n.payload != value {
                    return false;
                }
            }
            LeafPayload::CustomFun { sym, .. } => {
                let stored = region.children.get(n.payload as usize).0;
                if stored != sym {
                    return false;
                }
            }
            LeafPayload::None => {}
        }
        if children.is_empty() {
            return n.arity == 0;
        }
        if n.arity == 0 {
            return false;
        }
        let existing = region.child_slice(n);
        existing.len() == children.len() && existing == children
    }

    /// `(negative, denominator > 1, |numerator| == 1)` for a rational value.
    fn coeff_op_shape(c: Coeff8, big: &BigArena) -> (bool, bool, bool) {
        match c.as_small_int() {
            Some(v) => (v < 0, false, v.unsigned_abs() == 1),
            None => match c.as_small_rat() {
                Some((n, d)) => (n < 0, d > 1, n.unsigned_abs() == 1),
                None => big.with(c.big_id().unwrap(), |v| {
                    (
                        v.is_negative(),
                        v.den != 1,
                        v.num_i32_checked()
                            .map(|n| n.unsigned_abs() == 1)
                            .unwrap_or(false),
                    )
                }),
            },
        }
    }

    /// Arena owning a coefficient: a big reference tags its own region, so a
    /// base-region node may legitimately appear as a child of a scratch node
    /// (bottom-up rewrites). Reading it through the scratch `BigArena` would
    /// index the wrong table.
    #[inline]
    fn coeff_arena<'a>(&'a self, c: Coeff8, fallback: &'a BigArena) -> &'a BigArena {
        if c.is_big() {
            self.big_of_coeff(c)
        } else {
            fallback
        }
    }

    /// SymPy's `_coeff_isneg`: whether a term's leading numeric coefficient is
    /// negative. Only bare numbers and a `Mul`'s coefficient child qualify.
    fn leading_coeff_negative(&self, id: ExprId, big: &BigArena) -> bool {
        match self.op(id) {
            Op::Int | Op::Rat => self
                .coeff_of(id)
                .map(|c| c.is_negative(self.coeff_arena(c, big)))
                .unwrap_or(false),
            Op::Mul => {
                let n = self.node(id);
                if n.flags & NodeFlags::HAS_COEFF == 0 {
                    return false;
                }
                let children = self.children_of(id);
                children
                    .first()
                    .and_then(|&c| self.coeff_of(c))
                    .map(|c| c.is_negative(self.coeff_arena(c, big)))
                    .unwrap_or(false)
            }
            _ => false,
        }
    }

    fn compute_meta(
        &self,
        op: Op,
        flags: u8,
        arity: usize,
        leaf: LeafPayload,
        children: &[ExprId],
        big: &BigArena,
    ) -> NodeMeta {
        let mut feat: u32 = 0;
        let mut n_trig: u32 = 0;
        let mut n_ops: u32 = 0;

        // In a canonical `Mul` the leading coefficient is an ordinary child
        // node, but SymPy accounts for it inside the `Mul` branch rather than
        // traversing it as a Rational atom. Excluding it here prevents NEG/DIV
        // double counting.
        let coeff_child =
            if op == Op::Mul && flags & NodeFlags::HAS_COEFF != 0 && !children.is_empty() {
                children.first().copied()
            } else {
                None
            };
        for &c in children {
            let m = self.meta(c);
            feat |= m.feat_mask;
            n_trig += m.n_trig as u32;
            if Some(c) != coeff_child {
                n_ops += m.n_ops as u32;
            }
        }

        match op {
            Op::Zero => {}
            Op::Int => {
                if let LeafPayload::Coeff(c) = leaf {
                    if c.is_negative(self.coeff_arena(c, big)) {
                        n_ops += 1; // SymPy: negative integers cost one NEG
                    }
                }
            }
            Op::Rat => {
                feat |= FeatFlags::HAS_RAT;
                if let LeafPayload::Coeff(c) = leaf {
                    let (neg, denom, _) = Self::coeff_op_shape(c, self.coeff_arena(c, big));
                    if neg {
                        n_ops += 1;
                    }
                    if denom {
                        n_ops += 1;
                    }
                }
            }
            Op::Sym => {
                feat |= FeatFlags::HAS_SYM;
            }
            Op::Add => {
                feat |= FeatFlags::HAS_ADD;
                let all_negative = !children.is_empty()
                    && children
                        .iter()
                        .all(|&c| self.leading_coeff_negative(c, big));
                if all_negative {
                    // Each negative term contributes one NEG, and the sum adds
                    // `arity - 1` ADD/SUB operators: `-x - y` costs 3.
                    n_ops += arity.saturating_sub(1) as u32;
                } else {
                    // In a mixed sum SymPy strips each negative term's sign
                    // into the ADD/SUB operator instead of counting a NEG:
                    // `x - y` costs 1.
                    for &c in children {
                        if self.leading_coeff_negative(c, big) {
                            n_ops = n_ops.saturating_sub(1);
                        }
                    }
                    n_ops += arity.saturating_sub(1) as u32;
                }
            }
            Op::Mul => {
                feat |= FeatFlags::HAS_MUL;
                // Only a direct additive factor (or an already-unexpanded
                // factor) needs distribution; an `Add` inside an opaque `Fun`
                // argument must not mark the product as expandable.
                let child_unexpanded = children.iter().any(|&c| {
                    self.op(c) == Op::Add || self.meta(c).feat_mask & FeatFlags::HAS_UNEXPANDED != 0
                });
                if child_unexpanded {
                    feat |= FeatFlags::HAS_UNEXPANDED;
                }
                // SymPy's `count_ops` for Mul strips a leading negative
                // coefficient (NEG), splits the remainder into numerator and
                // denominator with `fraction()`, and counts the numerator's
                // own multiplication edges. That makes a unit numerator
                // (`-x`, `x/2`) absorb one MUL edge, while `(2/3)*x` keeps it.
                let k = match coeff_child {
                    Some(c) => {
                        let coeff = self.coeff_of(c).expect("coefficient child");
                        let (neg, denom, unit_num) =
                            Self::coeff_op_shape(coeff, self.coeff_arena(coeff, big));
                        let mut local = if unit_num {
                            (arity - 1).saturating_sub(1)
                        } else {
                            arity - 1
                        };
                        if denom {
                            local += 1; // DIV
                        }
                        if neg {
                            local += 1; // NEG
                        }
                        local as u32
                    }
                    None => arity.saturating_sub(1) as u32,
                };
                n_ops += k;
            }
            Op::Pow => {
                feat |= FeatFlags::HAS_POW;
                let positive_integer_exponent = children.len() == 2
                    && self.op(children[1]) == Op::Int
                    && self.coeff_of(children[1]).is_some_and(|c| {
                        c.to_integer(self.coeff_arena(c, big))
                            .is_some_and(|v| v > 0)
                    });
                if !positive_integer_exponent {
                    // Negative, fractional, or symbolic exponent: the node can
                    // contribute a denominator to `as_numer_denom_flat`.
                    feat |= FeatFlags::HAS_NON_POS_INT_POW;
                } else {
                    let base = children[0];
                    let base_unexpanded = self.op(base) == Op::Add
                        || matches!(self.op(base), Op::Mul | Op::Pow)
                        || self.meta(base).feat_mask & FeatFlags::HAS_UNEXPANDED != 0;
                    if base_unexpanded {
                        // `(a+b)^k`, `(a*b)^k`, `(a^k)^m`: one distribution
                        // pass is still needed before the expression is
                        // canonical.
                        feat |= FeatFlags::HAS_UNEXPANDED;
                    }
                }
                n_ops += 1;
            }
            Op::Fun => {
                feat |= FeatFlags::HAS_FUN;
                n_ops += 1;
                if is_custom_fun_flags(flags) {
                    feat |= FeatFlags::HAS_CUSTOM_FUN;
                } else if let Some(f) = fun_kind_from_flags(flags) {
                    feat |= f.feat_bit();
                    if f.is_trig() {
                        n_trig += 1;
                    }
                }
            }
            // `intern_ext` computes extension metadata from the side-table
            // record; this arm only keeps the match total for the generic
            // path (which never receives `Op::Ext`).
            Op::Ext => {
                feat |= FeatFlags::HAS_EXT;
            }
        }

        NodeMeta {
            hash64: 0, // filled by caller
            feat_mask: feat,
            n_trig: n_trig.min(u16::MAX as u32) as u16,
            n_ops: n_ops.min(u16::MAX as u32) as u16,
        }
    }

    // ------------------------------------------------------------------
    // Region lifecycle
    // ------------------------------------------------------------------

    /// Copies the scratch subgraph into the base region, returning the base id.
    /// Uses an explicit post-order stack (never recursion) and a thread-local
    /// flat memo, so repeated promotions allocate nothing after warmup.
    pub fn promote_to_base(&self, scratch_id: ExprId) -> ExprId {
        if !scratch_id.is_scratch() {
            return scratch_id;
        }

        let mut scratch = PromoteScratch::take();
        // Scratch ids are dense append-only indices; grow the flat memo once
        // and reuse it for every later promotion on this thread.
        scratch.map.resize(self.scratch.nodes.len(), u32::MAX);
        scratch.stack.push(PromoteTask::Visit(scratch_id));

        while let Some(task) = scratch.stack.pop() {
            match task {
                PromoteTask::Visit(id) => {
                    if !id.is_scratch() || scratch.get(id.index()).is_some() {
                        continue;
                    }
                    let n = self.scratch.nodes.get(id.index());
                    if n.arity == 0 {
                        let base_id = match n.op() {
                            Op::Zero | Op::Int | Op::Rat => {
                                let c = self.scratch.coeffs.get(n.payload as usize);
                                self.intern_int(RegionKind::Base, c)
                            }
                            Op::Sym => self.intern_sym(RegionKind::Base, SymbolId(n.payload)),
                            Op::Ext => {
                                let ext = self
                                    .scratch
                                    .ext_entry(n)
                                    .expect("extension record for scratch node");
                                if ext.kind == ExtKind::BigFloat {
                                    let bf = self
                                        .bigfloat_of(id)
                                        .expect("scratch bigfloat value")
                                        .clone();
                                    self.bigfloat(RegionKind::Base, bf)
                                } else {
                                    self.intern_ext(RegionKind::Base, ext, &[])
                                }
                            }
                            Op::Fun => {
                                if let Some(func) = self.fun_custom_symbol(id) {
                                    self.intern_custom_fun(RegionKind::Base, func, &[])
                                } else {
                                    let meta = self.scratch.meta.get(id.index());
                                    self.intern_node_with_meta(
                                        RegionKind::Base,
                                        Op::Fun,
                                        n.flags,
                                        &[],
                                        meta,
                                    )
                                }
                            }
                            _ => unreachable!("composite node with arity 0"),
                        };
                        scratch.insert(id.index(), base_id);
                    } else {
                        scratch.stack.push(PromoteTask::Finish(id));
                        for &c in self.scratch.child_slice(n).iter().rev() {
                            scratch.stack.push(PromoteTask::Visit(c));
                        }
                    }
                }
                PromoteTask::Finish(id) => {
                    if scratch.get(id.index()).is_some() {
                        continue;
                    }
                    let n = self.scratch.nodes.get(id.index());
                    let children = self.scratch.child_slice(n);
                    scratch.children.clear();
                    for &c in children {
                        if c.is_scratch() {
                            let promoted = scratch
                                .get(c.index())
                                .expect("child promoted before its parent");
                            scratch.children.push(promoted);
                        } else {
                            scratch.children.push(c);
                        }
                    }
                    let base_id = if n.op() == Op::Ext {
                        let ext = self
                            .scratch
                            .ext_entry(n)
                            .expect("extension record for scratch node");
                        if ext.kind == ExtKind::BigFloat {
                            let bf = self
                                .bigfloat_of(id)
                                .expect("scratch bigfloat value")
                                .clone();
                            self.bigfloat(RegionKind::Base, bf)
                        } else {
                            self.intern_ext(RegionKind::Base, ext, &scratch.children)
                        }
                    } else if n.op() == Op::Fun && is_custom_fun_flags(n.flags) {
                        let func = self.fun_custom_symbol(id).expect("custom function symbol");
                        self.intern_custom_fun(RegionKind::Base, func, &scratch.children)
                    } else {
                        let meta = self.scratch.meta.get(id.index());
                        self.intern_node_with_meta(
                            RegionKind::Base,
                            n.op(),
                            n.flags,
                            &scratch.children,
                            meta,
                        )
                    };
                    scratch.insert(id.index(), base_id);
                }
            }
        }

        let result = scratch
            .get(scratch_id.index())
            .expect("promotion memo must contain the root");
        scratch.recycle();
        result
    }

    /// O(1) clear of the scratch region: drops all scratch ids by resetting the
    /// append-only counters and the scratch intern index.
    pub fn reset_scratch(&mut self) {
        self.reset_scratch_shared();
    }

    /// Interior-mutable scratch reset.
    ///
    /// Only call this when the scratch region is exclusively owned: no other
    /// thread may be interning or reading scratch ids, and no live scratch
    /// [`ExprId`] may be held by a caller. [`ScratchScope`] establishes that
    /// ownership for the public rewrite entry points.
    pub fn reset_scratch_shared(&self) {
        self.scratch.reset_shared();
        self.scratch_big.clear();
        // Scratch ids restart at 0, so bump the generation every reset. A
        // fingerprint cache keyed on `(uid, epoch, expr_id)` can never reuse
        // an entry across this boundary.
        self.scratch_epoch.fetch_add(1, Ordering::Relaxed);
    }

    #[inline]
    pub fn base_node_count(&self) -> usize {
        self.base.node_count()
    }

    #[inline]
    pub fn scratch_node_count(&self) -> usize {
        self.scratch.node_count()
    }

    #[inline]
    pub fn scratch_children_count(&self) -> usize {
        self.scratch.children.len()
    }

    /// Number of live `ExtNode` side-table entries in the scratch region.
    /// After a `ScratchScope` drop this must be zero (leak reclamation test).
    #[inline]
    pub fn scratch_ext_count(&self) -> usize {
        self.scratch.ext.len()
    }

    #[inline]
    pub fn base_ext_count(&self) -> usize {
        self.base.ext.len()
    }

    /// Number of live arbitrary-precision float values in the scratch region.
    #[inline]
    pub fn scratch_bigfloat_count(&self) -> usize {
        self.scratch.bigfloats.len()
    }

    /// Number of live arbitrary-precision float values in the base region.
    #[inline]
    pub fn base_bigfloat_count(&self) -> usize {
        self.base.bigfloats.len()
    }

    #[inline]
    pub fn base_children_count(&self) -> usize {
        self.base.children.len()
    }
}

/// Node flag byte for an extension node. Floats (and exact complex values
/// carrying floats through their children) are not exact; everything else in
/// the extension space is symbolic and exact.
#[inline]
pub(crate) const fn ext_flags(kind: ExtKind) -> u8 {
    match kind {
        ExtKind::Float | ExtKind::BigFloat => 0,
        _ => NodeFlags::EXACT,
    }
}

/// Feature bits contributed by an extension kind (before child aggregation).
#[inline]
const fn ext_kind_feat(kind: ExtKind) -> u32 {
    match kind {
        ExtKind::Complex => FeatFlags::HAS_COMPLEX,
        ExtKind::Float | ExtKind::BigFloat => FeatFlags::HAS_FLOAT,
        ExtKind::Const => FeatFlags::HAS_CONST,
        ExtKind::Relation => FeatFlags::HAS_RELATION,
        ExtKind::Set => FeatFlags::HAS_SET,
        ExtKind::Special => FeatFlags::HAS_SPECIAL,
        ExtKind::Parallel => FeatFlags::HAS_PARALLEL,
        _ => 0,
    }
}

/// Local operation cost of an extension node (children are added on top).
#[inline]
const fn ext_ops(kind: ExtKind) -> u32 {
    match kind {
        ExtKind::Const | ExtKind::Float | ExtKind::BigFloat | ExtKind::Complex => 0,
        _ => 1,
    }
}

// ----------------------------------------------------------------------
// Scratch ownership
// ----------------------------------------------------------------------

/// RAII ownership token for the arena's scratch region.
///
/// Public rewrite entry points create one at the top of the call. Nested
/// entry points (e.g. `simplify` -> `trigsimp` -> `fu`) increment the same
/// per-arena reference count, so only the last drop reclaims the scratch
/// storage (nodes, children, metadata, coefficients, intern index and scratch
/// big-integer arena) in O(shards). The count is guarded by a mutex, which
/// both serializes concurrent rewrites on the same arena and prevents a
/// last-exit reset from racing a new entrant that is about to intern scratch
/// nodes. Unrelated arenas have independent counts.
pub struct ScratchScope<'a> {
    arena: &'a Arena,
}

impl<'a> ScratchScope<'a> {
    /// Enters a scratch scope for `arena`.
    pub fn enter(arena: &'a Arena) -> Self {
        *arena.scratch_users.lock() += 1;
        Self { arena }
    }
}

impl Drop for ScratchScope<'_> {
    fn drop(&mut self) {
        let mut users = self.arena.scratch_users.lock();
        *users -= 1;
        if *users == 0 {
            // Safe under the mutex: every scope increments before touching
            // scratch, and this branch runs only when no scope is active.
            self.arena.reset_scratch_shared();
        }
    }
}

// ----------------------------------------------------------------------
// Thread-local private arena pool
// ----------------------------------------------------------------------
//
// `factor_expr`, `factor_multivariate_z` and `apart` work in a private arena
// so they never touch the caller's regions. Allocating a fresh `Arena` per
// call pays the shard tables, the `BigArena` vectors and the zero/one
// interning every time; the pool keeps one reset arena per thread instead.
//
// Reentrancy: the guard owns the arena it hands out (the pool slot is empty
// while it lives), so a nested call simply builds a fresh arena. On drop the
// regions and `base_big` are cleared before the arena returns to the slot, so
// a pooled arena is byte-for-byte as empty as a fresh one — in particular a
// caller's `base_big_delta == 0` invariant is unaffected.

thread_local! {
    static PRIVATE_ARENA_POOL: RefCell<Option<Arena>> = const { RefCell::new(None) };
}

/// RAII borrow of the thread-local private arena.
///
/// Dereferences to [`Arena`]; on drop the arena is reset (all regions and
/// `base_big` cleared, `ExprId::ZERO`/`ONE` re-interned) and returned to the
/// pool when no outer guard owns it.
pub struct PrivateArenaGuard {
    arena: Option<Arena>,
}

impl PrivateArenaGuard {
    #[inline]
    pub fn arena(&self) -> &Arena {
        self.arena.as_ref().expect("private arena guard is live")
    }
}

impl std::ops::Deref for PrivateArenaGuard {
    type Target = Arena;

    #[inline]
    fn deref(&self) -> &Arena {
        self.arena()
    }
}

impl Drop for PrivateArenaGuard {
    fn drop(&mut self) {
        let Some(mut arena) = self.arena.take() else {
            return;
        };
        reset_private_arena(&mut arena);
        PRIVATE_ARENA_POOL.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                *slot = Some(arena);
            }
        });
    }
}

/// Restores an arena to the exact state of `Arena::new(1)`.
fn reset_private_arena(arena: &mut Arena) {
    arena.base.clear();
    arena.scratch.reset_shared();
    arena.scratch_epoch.fetch_add(1, Ordering::Relaxed);
    // The base region is cleared, so base ids are reused too. A fresh uid
    // starts a new logical arena identity: an old cache entry keyed on the
    // previous uid can never alias the new nodes.
    arena.uid = next_arena_uid();
    arena.base_big.clear();
    arena.scratch_big.clear();
    // The memo stores `base_big` ids, which the clear above invalidates.
    arena.promote_memo.lock().clear();
    // `Arena::new` interns zero and one first; the frozen ids depend on it.
    let zero = arena.intern_int(RegionKind::Base, Coeff8::ZERO);
    let one = arena.intern_int(RegionKind::Base, Coeff8::ONE);
    debug_assert_eq!(zero, ExprId::ZERO, "zero must keep the frozen id");
    debug_assert_eq!(one, ExprId::ONE, "one must keep the frozen id");
}

/// Borrows the thread-local private arena, creating one on first use and on
/// reentrant calls.
pub fn private_arena() -> PrivateArenaGuard {
    let pooled = PRIVATE_ARENA_POOL.with(|slot| slot.borrow_mut().take());
    PrivateArenaGuard {
        arena: Some(pooled.unwrap_or_else(|| Arena::new(1))),
    }
}
