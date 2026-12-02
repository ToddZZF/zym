//! Append-only symbol table with attribute bits.
//!
//! Symbols are interned by name. The per-symbol content hash is computed from
//! the name (and attributes) rather than from the numeric id, so canonical
//! ordering and `NodeMeta::hash64` values are identical in arenas that register
//! symbols in different orders.
//!
//! Registration only needs `&self`: symbol records live in a lock-free-read
//! [`ChunkedVec`], and the name map is a `RwLock<HashMap<...>>` whose write lock
//! serialises id allocation. Attributes are immutable once a symbol is
//! published.

use bytemuck::{Pod, Zeroable};

use crate::arena::ChunkedVec;
use crate::node::FunKind;
use foldhash::fast::FixedState;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};

/// 1024 symbol records per chunk keeps the first allocation small while the
/// chunk table still addresses up to `MAX_CHUNKS * 1024` symbols.
const SYMBOL_CHUNK_SHIFT: usize = 10;

/// Symbol handle. 4 bytes, same width as `ExprId`.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Pod, Zeroable)]
pub struct SymbolId(pub u32);

const _: () = assert!(std::mem::size_of::<SymbolId>() == 4);

/// A function reference accepted by [`crate::Arena::fun`]: either a built-in
/// fast-path function or a user-defined function named by a symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionId {
    Builtin(FunKind),
    Custom(SymbolId),
}

impl From<FunKind> for FunctionId {
    fn from(f: FunKind) -> Self {
        Self::Builtin(f)
    }
}

impl From<SymbolId> for FunctionId {
    fn from(s: SymbolId) -> Self {
        Self::Custom(s)
    }
}

/// Symbol attribute bits (see `01-symbolica.md` §2.2).
pub struct SymbolAttributes;
impl SymbolAttributes {
    pub const NONE: u32 = 0;
    pub const LINEAR: u32 = 1 << 0;
    pub const SYMMETRIC: u32 = 1 << 1;
    pub const ANTISYMMETRIC: u32 = 1 << 2;
    pub const CYCLESYMMETRIC: u32 = 1 << 3;
    pub const SCALAR: u32 = 1 << 4;

    /// Mathematical assumption bits live in the upper part of `attrs`; the
    /// five symmetry bits above are untouched. Bits 8..21 hold the 13
    /// assumption flags (including `zero`), leaving bits 5..8 for future
    /// structural attributes.
    pub const ASSUMPTION_SHIFT: u32 = 8;
    pub const ASSUMPTION_WIDTH: u32 = 13;
    pub const ASSUMPTION_MASK: u32 =
        ((1u32 << Self::ASSUMPTION_WIDTH) - 1) << Self::ASSUMPTION_SHIFT;

    #[inline(always)]
    pub const fn assumption_bits(assumptions: crate::assumptions::Assumptions) -> u32 {
        (assumptions.0 << Self::ASSUMPTION_SHIFT) & Self::ASSUMPTION_MASK
    }

    #[inline(always)]
    pub const fn assumptions(attrs: u32) -> crate::assumptions::Assumptions {
        crate::assumptions::Assumptions((attrs & Self::ASSUMPTION_MASK) >> Self::ASSUMPTION_SHIFT)
    }
}

#[derive(Clone, Debug)]
pub struct SymbolData {
    pub name: String,
    pub attrs: u32,
    /// Deterministic content hash of `(name, attrs)`.
    pub hash64: u64,
}

pub struct SymbolTable {
    symbols: ChunkedVec<SymbolData, SYMBOL_CHUNK_SHIFT>,
    by_name: RwLock<HashMap<String, SymbolId>>,
    /// Number of fully written records. Published with a release store after
    /// the record body, so `len`/`iter` never observe an unwritten slot.
    published: AtomicUsize,
    hasher_state: FixedState,
}

impl SymbolTable {
    pub const DETERMINISTIC_SEED: u64 = 0x5A59_4D5F_5359_4D30; // "ZYM_SYM0"

    pub fn new() -> Self {
        Self {
            symbols: ChunkedVec::new(),
            by_name: RwLock::new(HashMap::new()),
            published: AtomicUsize::new(0),
            hasher_state: FixedState::with_seed(Self::DETERMINISTIC_SEED),
        }
    }

    #[inline]
    fn name_hash(&self, name: &str, attrs: u32) -> u64 {
        let mut h = self.hasher_state.build_hasher();
        h.write_u8(0x53); // symbol domain separator
        h.write(name.as_bytes());
        h.write_u32(attrs);
        h.finish()
    }

    /// Interns a symbol by name, preserving previously registered attributes.
    pub fn intern(&self, name: &str) -> SymbolId {
        self.intern_with_attrs(name, SymbolAttributes::NONE)
    }

    /// Looks an already registered symbol up by name without creating one.
    ///
    /// Used by the calculus engines to allocate fresh internal symbols whose
    /// names are guaranteed not to collide with user symbols.
    #[inline]
    pub fn lookup(&self, name: &str) -> Option<SymbolId> {
        self.by_name.read().get(name).copied()
    }

    /// Interns a symbol with immutable attribute bits.
    ///
    /// Attributes are fixed at first registration: re-registering with a
    /// different non-zero mask panics instead of mutating `hash64` in place,
    /// which would invalidate the hashes of already-interned nodes that
    /// reference this symbol. Passing `attrs == 0` (or the exact same mask) is
    /// always accepted.
    pub fn intern_with_attrs(&self, name: &str, attrs: u32) -> SymbolId {
        let existing = {
            let map = self.by_name.read();
            map.get(name).copied()
        };
        if let Some(id) = existing {
            self.assert_attrs_unchanged(id, name, attrs);
            return id;
        }
        let hash64 = self.name_hash(name, attrs);
        // The write lock serialises id allocation and publication: ids are
        // reserved, written and published in increasing order, and the name
        // map entry appears only after the record body is complete.
        let mut map = self.by_name.write();
        if let Some(&id) = map.get(name) {
            self.assert_attrs_unchanged(id, name, attrs);
            return id;
        }
        let id = SymbolId(self.symbols.reserve(1) as u32);
        self.symbols.set(
            id.0 as usize,
            SymbolData {
                name: name.to_owned(),
                attrs,
                hash64,
            },
        );
        self.published.store(id.0 as usize + 1, Ordering::Release);
        map.insert(name.to_owned(), id);
        id
    }

    fn assert_attrs_unchanged(&self, id: SymbolId, name: &str, attrs: u32) {
        let current = self.get(id).attrs;
        assert!(
            attrs == SymbolAttributes::NONE || attrs == current,
            "symbol `{name}` was registered with attributes {current:#x} and \
             attributes are immutable (requested {attrs:#x})"
        );
    }

    /// Interns a symbol with mathematical assumptions.
    ///
    /// The assumption set is implication-closed and contradiction-checked
    /// before registration; conflicting sets panic (attributes are immutable
    /// after the first registration, so a contradictory request can never be
    /// silently merged into an existing symbol).
    pub fn intern_with_assumptions(
        &self,
        name: &str,
        assumptions: crate::assumptions::Assumptions,
    ) -> SymbolId {
        let closed = assumptions
            .closed()
            .unwrap_or_else(|err| panic!("symbol `{name}`: {err}"));
        self.intern_with_attrs(name, SymbolAttributes::assumption_bits(closed))
    }

    /// Mathematical assumptions recorded for a symbol (already closed).
    #[inline]
    pub fn assumptions(&self, id: SymbolId) -> crate::assumptions::Assumptions {
        SymbolAttributes::assumptions(self.get(id).attrs)
    }

    #[inline]
    pub fn attrs(&self, id: SymbolId) -> u32 {
        self.get(id).attrs
    }

    /// Confirms an already registered symbol's attribute mask. Attributes
    /// cannot be changed after registration; a conflicting mask panics.
    pub fn set_attrs(&self, id: SymbolId, attrs: u32) {
        let name = self.name(id).to_owned();
        self.assert_attrs_unchanged(id, &name, attrs);
    }

    #[inline]
    pub fn get(&self, id: SymbolId) -> &SymbolData {
        // Ids handed out by `intern*` are published, but a caller could pass a
        // guessed id. Refuse anything at or beyond the published count so a
        // concurrent reservation that has not been written yet can never be
        // read through the safe API.
        assert!(
            (id.0 as usize) < self.len(),
            "symbol id {} is not published",
            id.0
        );
        self.symbols.get_ref(id.0 as usize)
    }

    #[inline]
    pub fn name(&self, id: SymbolId) -> &str {
        &self.get(id).name
    }

    #[inline]
    pub fn hash64(&self, id: SymbolId) -> u64 {
        self.get(id).hash64
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.published.load(Ordering::Acquire)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&mut self) {
        self.symbols.clear();
        self.by_name.get_mut().clear();
        *self.published.get_mut() = 0;
    }

    pub fn iter(&self) -> impl Iterator<Item = (SymbolId, &SymbolData)> {
        (0..self.len()).map(|i| (SymbolId(i as u32), self.get(SymbolId(i as u32))))
    }
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}
