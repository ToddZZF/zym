//! Multivariate polynomial context: FLINT-style uniform field-width bit
//! packing with one overflow guard bit per field.
//!
//! Fields never cross a 64-bit word. The physical slot layout (least
//! significant slot first) is:
//!
//! * `Lex`:        `x_{n-1} ... x_0`
//! * `DegLex`:    `x_{n-1} ... x_0 deg`
//! * `DegRevLex`: `x_0 x_1 ... x_{n-1} deg` (degree in the top slot, variables
//!   reversed so a `cmpmask` XOR turns the comparison into reverse-lex)

use std::sync::Arc;

use zym_core::RegionKind;

pub const MPOLY_MIN_BITS: u8 = 8;
pub const BIT_WIDTHS: [u8; 5] = [8, 16, 21, 32, 64];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Ordering {
    Lex,
    DegLex,
    DegRevLex,
}

impl Ordering {
    #[inline]
    pub const fn has_degree_field(self) -> bool {
        !matches!(self, Ordering::Lex)
    }
}

/// Precomputed packing plan for one ordering / bit width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MPolyCtx {
    /// Region that owns the coefficients' `BigArena` values.
    ///
    /// Expressed in the context (not in each `MPoly`) so every intermediate
    /// polynomial constructed from `ctx.clone()` keeps the same ownership.
    /// Base expressions use `base_big`; polynomials built from a Scratch DAG
    /// (for example inside `cancel`/`simplify`) stay in `scratch_big` and
    /// never leak temporary big integers into `base_big`.
    pub region: RegionKind,
    pub nvars: usize,
    pub ord: Ordering,
    /// Field width in bits (one guard bit included).
    pub bits: u8,
    /// Number of fields per 64-bit word (`floor(64 / bits)`).
    pub fields_per_word: usize,
    /// Number of 64-bit words per exponent vector.
    pub words_per_exp: usize,
    /// `nvars + (ordering has a total-degree field)`.
    pub nfields: usize,
    /// Physical field slot of each variable.
    ///
    /// The tables are immutable after construction and shared behind `Arc`,
    /// so cloning a context (which every `MPoly` construction does, since the
    /// context is stored by value) is a handful of refcount bumps and no heap
    /// allocation.
    pub var_field: Arc<[usize]>,
    /// Word holding each variable's field (precomputed `slot_word`).
    pub var_word: Arc<[u32]>,
    /// Bit shift of each variable's field within its word (precomputed
    /// `slot_shift`); dense kernels read it instead of a runtime division.
    pub var_shift: Arc<[u32]>,
    /// Word and bit shift of the total-degree field; unused for `Lex`.
    pub deg_word: u32,
    pub deg_shift: u32,
    /// XOR mask per word for monomial comparison (all zero for Lex/DegLex).
    pub cmpmask: Arc<[u64]>,
    /// Bit `bits-1` of each field, set.
    pub overflow_mask: Arc<[u64]>,
}

impl MPolyCtx {
    /// Creates a Base-region context starting at `MPOLY_MIN_BITS`.
    pub fn new(nvars: usize, ord: Ordering) -> Self {
        Self::with_bits_in_region(RegionKind::Base, nvars, ord, MPOLY_MIN_BITS)
    }

    /// Creates a Base-region context with an explicit field width.
    pub fn with_bits(nvars: usize, ord: Ordering, bits: u8) -> Self {
        Self::with_bits_in_region(RegionKind::Base, nvars, ord, bits)
    }

    /// Creates a context whose coefficients live in `region`.
    pub fn new_in_region(region: RegionKind, nvars: usize, ord: Ordering) -> Self {
        Self::with_bits_in_region(region, nvars, ord, MPOLY_MIN_BITS)
    }

    /// Creates a region-owned context with an explicit field width.
    pub fn with_bits_in_region(region: RegionKind, nvars: usize, ord: Ordering, bits: u8) -> Self {
        assert!(nvars > 0, "at least one variable is required");
        assert!(
            BIT_WIDTHS.contains(&bits),
            "bits must be one of 8, 16, 21, 32, 64"
        );
        let fields_per_word = 64 / bits as usize;
        let nfields = nvars + ord.has_degree_field() as usize;
        let words_per_exp = nfields.div_ceil(fields_per_word);

        let mut var_field = Vec::with_capacity(nvars);
        match ord {
            Ordering::Lex | Ordering::DegLex => {
                // x_0 occupies the highest variable slot.
                for i in 0..nvars {
                    var_field.push(nvars - 1 - i);
                }
            }
            Ordering::DegRevLex => {
                for i in 0..nvars {
                    var_field.push(i);
                }
            }
        }

        let field_mask: u64 = if bits == 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        let guard: u64 = 1u64 << (bits - 1);

        // Field locations are fixed for the lifetime of the context. Dense
        // kernels read them once per emitted term, so resolve the slot
        // divisions here instead of repeating them in every pack/unpack.
        let mut var_word = Vec::with_capacity(nvars);
        let mut var_shift = Vec::with_capacity(nvars);
        for &slot in &var_field {
            var_word.push((slot / fields_per_word) as u32);
            var_shift.push(((slot % fields_per_word) * bits as usize) as u32);
        }
        let (deg_word, deg_shift) = if ord.has_degree_field() {
            let slot = nvars;
            (
                (slot / fields_per_word) as u32,
                ((slot % fields_per_word) * bits as usize) as u32,
            )
        } else {
            (0, 0)
        };

        let mut overflow_mask = vec![0u64; words_per_exp];
        for s in 0..nfields {
            let w = s / fields_per_word;
            let off = (s % fields_per_word) * bits as usize;
            overflow_mask[w] |= guard << off;
        }

        let mut cmpmask = vec![0u64; words_per_exp];
        if ord == Ordering::DegRevLex {
            // Invert everything except the top (degree) field.
            let deg_slot = nvars;
            let deg_w = deg_slot / fields_per_word;
            let deg_off = (deg_slot % fields_per_word) * bits as usize;
            for (w, m) in cmpmask.iter_mut().enumerate() {
                *m = u64::MAX;
                if w == deg_w {
                    *m &= !(field_mask << deg_off);
                }
            }
            // Unused padding bits above the used fields are inverted too; they
            // are zero in every canonical exponent so this is harmless.
        }

        // Keep the field mask available through a helper.
        let _ = field_mask;

        Self {
            region,
            nvars,
            ord,
            bits,
            fields_per_word,
            words_per_exp,
            nfields,
            var_field: Arc::from(var_field),
            var_word: Arc::from(var_word),
            var_shift: Arc::from(var_shift),
            deg_word,
            deg_shift,
            cmpmask: Arc::from(cmpmask),
            overflow_mask: Arc::from(overflow_mask),
        }
    }

    #[inline]
    pub const fn field_mask(&self) -> u64 {
        if self.bits == 64 {
            u64::MAX
        } else {
            (1u64 << self.bits) - 1
        }
    }

    #[inline]
    pub const fn max_stored_exp(&self) -> u64 {
        1u64 << (self.bits - 1)
    }

    #[inline(always)]
    pub const fn slot_word(&self, slot: usize) -> usize {
        slot / self.fields_per_word
    }

    #[inline(always)]
    pub const fn slot_shift(&self, slot: usize) -> usize {
        (slot % self.fields_per_word) * self.bits as usize
    }

    #[inline(always)]
    pub fn degree_slot(&self) -> Option<usize> {
        if self.ord.has_degree_field() {
            Some(self.nvars)
        } else {
            None
        }
    }

    /// Packs per-variable exponents (computing the total degree field).
    ///
    /// # Panics
    ///
    /// Panics when any exponent (or the total degree) would touch its field's
    /// guard bit. Silent truncation would corrupt monomial orderings and
    /// divisibility tests, so callers that can exceed the current width must
    /// repack through [`MPolyCtx::bits_for_max`] first (see
    /// [`MPolyCtx::required_bits_for_sums`]).
    pub fn pack(&self, vars: &[u64]) -> Vec<u64> {
        assert_eq!(vars.len(), self.nvars);
        let limit = self.max_stored_exp();
        let mut words = vec![0u64; self.words_per_exp];
        let mut degree: u64 = 0;
        for (i, &v) in vars.iter().enumerate() {
            assert!(
                v < limit,
                "exponent {v} does not fit the {}-bit guarded field (max {})",
                self.bits,
                limit - 1
            );
            degree = degree.saturating_add(v);
            let w = self.var_word[i] as usize;
            let sh = self.var_shift[i];
            words[w] |= v << sh;
        }
        if self.ord.has_degree_field() {
            assert!(
                degree < limit,
                "total degree {degree} does not fit the {}-bit guarded degree field (max {})",
                self.bits,
                limit - 1
            );
            words[self.deg_word as usize] |= degree << self.deg_shift;
        }
        words
    }

    /// Packs per-variable exponents into `out` (one word per field).
    ///
    /// Like [`MPolyCtx::pack`], but writes into a caller-provided buffer so
    /// dense kernels can emit terms without allocating.
    ///
    /// # Panics
    ///
    /// Assumes the guard-bit budget is already satisfied (see
    /// [`MPolyCtx::required_bits_for_sums`]).
    #[inline]
    pub fn pack_into(&self, vars: &[u64], out: &mut [u64]) {
        debug_assert_eq!(out.len(), self.words_per_exp);
        debug_assert_eq!(vars.len(), self.nvars);
        if self.words_per_exp == 1 {
            // Single-word fast path: every field is self-contained, so the word
            // is built from shifts alone instead of memset then OR-ing, and no
            // slot division is needed.
            out[0] = self.pack_word(vars);
            return;
        }
        out.fill(0);
        let mut degree: u64 = 0;
        for (i, &v) in vars.iter().enumerate() {
            degree += v;
            out[self.var_word[i] as usize] |= v << self.var_shift[i];
        }
        if self.ord.has_degree_field() {
            out[self.deg_word as usize] |= degree << self.deg_shift;
        }
    }

    /// Total degree stored in a packed exponent vector.
    #[inline]
    pub fn degree_of(&self, exps: &[u64]) -> u64 {
        if self.ord.has_degree_field() {
            (exps[self.deg_word as usize] >> self.deg_shift) & self.field_mask()
        } else {
            0
        }
    }

    /// Packs per-variable exponents into the single exponent word.
    ///
    /// Only valid when `words_per_exp == 1`; the dense array paths use this to
    /// emit a term without allocating a fresh exponent vector per monomial.
    ///
    /// # Panics
    ///
    /// Debug-asserts the single-word precondition. Like [`MPolyCtx::pack`], it
    /// assumes the guard-bit budget is already satisfied.
    #[inline]
    pub fn pack_word(&self, vars: &[u64]) -> u64 {
        debug_assert_eq!(self.words_per_exp, 1);
        debug_assert_eq!(vars.len(), self.nvars);
        let mut degree: u64 = 0;
        let mut word: u64 = 0;
        for (i, &v) in vars.iter().enumerate() {
            degree += v;
            word |= v << self.var_shift[i];
        }
        if self.ord.has_degree_field() {
            word |= degree << self.deg_shift;
        }
        word
    }

    /// Whether `vars` could be packed without touching a guard bit.
    pub fn fits(&self, vars: &[u64]) -> bool {
        if vars.len() != self.nvars {
            return false;
        }
        let limit = self.max_stored_exp();
        let mut degree: u64 = 0;
        for &v in vars {
            if v >= limit {
                return false;
            }
            degree = degree.saturating_add(v);
        }
        !self.ord.has_degree_field() || degree < limit
    }

    /// Unpacks per-variable exponents (ignoring the degree field).
    ///
    /// # Panics
    ///
    /// Debug-asserts the buffer sizes; the dense kernels call this once per
    /// input term on the multiply fast path, so the checks are not paid there.
    #[inline]
    pub fn unpack(&self, words: &[u64], out: &mut [u64]) {
        debug_assert_eq!(words.len(), self.words_per_exp);
        debug_assert_eq!(out.len(), self.nvars);
        if self.words_per_exp == 1 {
            // Single-word fast path: one load, a shift and a mask per field.
            let word = words[0];
            let mask = self.field_mask();
            for (i, o) in out.iter_mut().enumerate() {
                *o = (word >> self.var_shift[i]) & mask;
            }
            return;
        }
        let mask = self.field_mask();
        for (i, o) in out.iter_mut().enumerate() {
            *o = (words[self.var_word[i] as usize] >> self.var_shift[i]) & mask;
        }
    }

    pub fn unpack_vec(&self, words: &[u64]) -> Vec<u64> {
        let mut out = vec![0u64; self.nvars];
        self.unpack(words, &mut out);
        out
    }

    /// Smallest supported width that can store `max_per_var` (and its total
    /// degree) without touching the guard bit.
    pub fn bits_for_max(&self, max_per_var: &[u64]) -> u8 {
        assert_eq!(max_per_var.len(), self.nvars);
        let max_var = max_per_var.iter().copied().max().unwrap_or(0);
        let degree: u64 = max_per_var
            .iter()
            .fold(0u64, |acc, &x| acc.saturating_add(x));
        let need = max_var.max(if self.ord.has_degree_field() {
            degree
        } else {
            0
        });
        bits_for_need(need)
    }

    /// Returns the upgraded width if the current width cannot hold the sums,
    /// otherwise the current width.
    ///
    /// The operands' maximum total degrees are not available here, so their
    /// per-variable maxima are summed (a valid upper bound). Callers that know
    /// the true degrees should use
    /// [`MPolyCtx::required_bits_for_sums_with_deg`].
    pub fn required_bits_for_sums(&self, a_max: &[u64], b_max: &[u64]) -> u8 {
        let a_deg = a_max.iter().fold(0u64, |acc, &x| acc.saturating_add(x));
        let b_deg = b_max.iter().fold(0u64, |acc, &x| acc.saturating_add(x));
        self.required_bits_for_sums_with_deg(a_max, b_max, a_deg, b_deg)
    }

    /// Returns the upgraded width if the current width cannot hold the sums,
    /// otherwise the current width, given the operands' maximum total degrees.
    ///
    /// A product exponent is at most `a_max[k] + b_max[k]` in variable `k`,
    /// and its total degree at most `a_deg + b_deg`; testing those two bounds
    /// instead of a single per-variable sum keeps wide but low-degree products
    /// (`d >= 16` Fateman) at their current width.
    pub fn required_bits_for_sums_with_deg(
        &self,
        a_max: &[u64],
        b_max: &[u64],
        a_deg: u64,
        b_deg: u64,
    ) -> u8 {
        assert_eq!(a_max.len(), self.nvars);
        assert_eq!(b_max.len(), self.nvars);
        let mut max_var = 0u64;
        for (&x, &y) in a_max.iter().zip(b_max) {
            max_var = max_var.max(x.saturating_add(y));
        }
        let need = if self.ord.has_degree_field() {
            max_var.max(a_deg.saturating_add(b_deg))
        } else {
            max_var
        };
        bits_for_need(need).max(self.bits)
    }

    pub fn with_ord_bits(&self, bits: u8) -> Self {
        Self::with_bits_in_region(self.region, self.nvars, self.ord, bits)
    }
}

/// Smallest supported width whose guarded field holds `need`.
fn bits_for_need(need: u64) -> u8 {
    for &b in BIT_WIDTHS.iter() {
        if need < (1u64 << (b - 1)) {
            // Also ensure the field count still fits the chosen width in a
            // reasonable number of words (always true: fields per word is
            // >= 1, words_per_exp grows automatically).
            return b;
        }
    }
    panic!("exponent {need} does not fit in a 64-bit guarded field");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_round_trip() {
        for ord in [Ordering::Lex, Ordering::DegLex, Ordering::DegRevLex] {
            for bits in BIT_WIDTHS {
                let ctx = MPolyCtx::with_bits(3, ord, bits);
                let vars = [1u64, 2, 3];
                let packed = ctx.pack(&vars);
                assert_eq!(packed.len(), ctx.words_per_exp);
                assert_eq!(ctx.unpack_vec(&packed), vars);
            }
        }
    }
}
