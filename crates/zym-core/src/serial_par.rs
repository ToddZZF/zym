//! Serial stand-ins for the small Rayon surface used by the engine crates.
//!
//! On `wasm32` the workspace must not link `rayon`/`crossbeam` at all (the
//! platform is single-threaded and the crates would only add ~67 KB of dead
//! code). The engine crates keep their parallel code behind
//! `#[cfg(not(target_arch = "wasm32"))]` and import this module otherwise, so
//! the same call chains compile unchanged and execute sequentially.

/// Iterator adapter mirroring the subset of Rayon's parallel-iterator API that
/// the engine crates use (`map`, `enumerate`, `map_init`, `collect`,
/// `for_each`, `reduce`).
pub struct Serial<I> {
    iter: I,
}

impl<I: Iterator> Serial<I> {
    /// Serial `map`.
    #[inline]
    pub fn map<B, F>(self, f: F) -> Serial<core::iter::Map<I, F>>
    where
        F: FnMut(I::Item) -> B,
    {
        Serial {
            iter: self.iter.map(f),
        }
    }

    /// Serial `enumerate`.
    #[inline]
    pub fn enumerate(self) -> Serial<core::iter::Enumerate<I>> {
        Serial {
            iter: self.iter.enumerate(),
        }
    }

    /// Serial `map_init`; the initializer is called once and the state is
    /// reused for every item.
    pub fn map_init<B, T, F, INIT>(
        mut self,
        mut init: INIT,
        mut f: F,
    ) -> Serial<impl Iterator<Item = B>>
    where
        INIT: FnMut() -> T,
        F: FnMut(&mut T, I::Item) -> B,
    {
        let mut state = init();
        Serial {
            iter: core::iter::from_fn(move || self.iter.next().map(|item| f(&mut state, item))),
        }
    }

    /// No-op scheduling hint (serial iteration has no minimum length).
    #[inline]
    pub fn with_min_len(self, _min: usize) -> Self {
        self
    }

    /// No-op scheduling hint.
    #[inline]
    pub fn with_max_len(self, _max: usize) -> Self {
        self
    }

    /// Serial `collect`.
    #[inline]
    pub fn collect<C: FromIterator<I::Item>>(self) -> C {
        self.iter.collect()
    }

    /// Serial `for_each`.
    #[inline]
    pub fn for_each<F: FnMut(I::Item)>(self, f: F) {
        self.iter.for_each(f);
    }

    /// Serial `reduce(identity, op)`.
    pub fn reduce<ID, OP>(mut self, identity: ID, op: OP) -> I::Item
    where
        ID: Fn() -> I::Item,
        OP: Fn(I::Item, I::Item) -> I::Item,
    {
        let mut acc = identity();
        for item in self.iter.by_ref() {
            acc = op(acc, item);
        }
        acc
    }
}

impl<I: IntoIterator> IntoIterator for Serial<I> {
    type Item = I::Item;
    type IntoIter = I::IntoIter;

    fn into_iter(self) -> I::IntoIter {
        self.iter.into_iter()
    }
}

/// `into_par_iter` for any serial iterable.
pub trait SerialIntoParIter {
    type Item;
    type Into: Iterator<Item = Self::Item>;
    fn into_par_iter(self) -> Serial<Self::Into>;
}

impl<I: IntoIterator> SerialIntoParIter for I {
    type Item = I::Item;
    type Into = I::IntoIter;

    #[inline]
    fn into_par_iter(self) -> Serial<I::IntoIter> {
        Serial {
            iter: self.into_iter(),
        }
    }
}

/// `par_iter` / `par_iter_mut` for slices and vectors.
pub trait SerialSlice<T> {
    fn par_iter(&self) -> Serial<core::slice::Iter<'_, T>>;
    fn par_iter_mut(&mut self) -> Serial<core::slice::IterMut<'_, T>>;
    fn par_chunks_mut(&mut self, chunk: usize) -> Serial<core::slice::ChunksMut<'_, T>>;
}

impl<T> SerialSlice<T> for [T] {
    #[inline]
    fn par_iter(&self) -> Serial<core::slice::Iter<'_, T>> {
        Serial { iter: self.iter() }
    }

    #[inline]
    fn par_iter_mut(&mut self) -> Serial<core::slice::IterMut<'_, T>> {
        Serial {
            iter: self.iter_mut(),
        }
    }

    #[inline]
    fn par_chunks_mut(&mut self, chunk: usize) -> Serial<core::slice::ChunksMut<'_, T>> {
        Serial {
            iter: self.chunks_mut(chunk),
        }
    }
}

/// Worker width on a single-threaded target.
#[inline]
pub const fn current_num_threads() -> usize {
    1
}
