//! Exact division and univariate Euclidean algorithms.
//!
//! Modular GCD verification needs `divides(A, G)`: a fast exact trial division
//! that rejects a candidate as soon as its leading term cannot be cancelled.
//! The multivariate routine below is Johnson's heap-style long division on the
//! packed SoA term stream: at every step the largest remaining dividend term
//! must be divisible (in both its exponent vector and its coefficient) by the
//! leading term of the divisor.
//!
//! The univariate routines are the base case of the recursive modular GCD:
//! `divrem` and a monic-normalised Euclidean `gcd` in `Z_p[x]`.

use std::cmp::Ordering as CmpOrdering;
use std::collections::BinaryHeap;

use foldhash::fast::FixedState;
use hashbrown::HashMap as HashbrownMap;
use smallvec::SmallVec;
use zym_core::{BigArena, Coeff8, Nmod};

use crate::ctx::MPolyCtx;
use crate::monomial::{monomial_add_into, monomial_cmp, monomial_divides, monomial_sub_into};
use crate::mpoly::{MPoly, NmodMPoly};

/// Exponent vectors up to four words stay inline; wider packings fall back to
/// a heap allocation, exactly like `HeapEntry` in the multiplication kernels.
type ExpVec = SmallVec<[u64; 4]>;

/// Remainder map with the same fast hasher the arena uses. `hashbrown`'s
/// default `SipHash13` costs more than the cancellation itself on small
/// quotients, and every key here is a packed monomial (`u64` or `SmallVec`).
type HashMap<K, V> = HashbrownMap<K, V, FixedState>;

fn new_map<K, V>(cap: usize) -> HashMap<K, V> {
    HashMap::with_capacity_and_hasher(cap, FixedState::default())
}

fn exp_vec(words: usize) -> ExpVec {
    let mut v = ExpVec::new();
    v.resize(words, 0);
    v
}

// ----------------------------------------------------------------------
// MPoly: exact multivariate division over Z (and over Q when the inputs
// already carry rational coefficients)
// ----------------------------------------------------------------------

impl MPoly {
    /// Exact multivariate division: returns the quotient `Q` with
    /// `self == Q * divisor` when `divisor` divides `self`, otherwise `None`.
    ///
    /// The cancellation loop is Johnson's lazy-heap long division: the current
    /// remainder lives in a hash map keyed by monomial, every coefficient
    /// update pushes a heap entry, and stale entries are discarded on pop.
    /// Each accepted leading term costs `O(log)` plus one cancellation pass
    /// over the divisor, giving `O(|Q| |B| log)` without re-sorting the
    /// remainder.
    ///
    /// # Panics
    ///
    /// Panics when `divisor` is the zero polynomial.
    pub fn divides(&self, divisor: &Self, big: &BigArena) -> Option<MPoly> {
        let _stage = zym_core::timer("divides");
        assert!(!divisor.is_empty(), "cannot divide by the zero polynomial");
        assert_eq!(
            self.ctx.nvars, divisor.ctx.nvars,
            "dividend and divisor must share a variable count"
        );
        assert_eq!(
            self.ctx.ord, divisor.ctx.ord,
            "dividend and divisor must share a monomial ordering"
        );
        if self.ctx != divisor.ctx {
            // Multiplication repacks to a wider guard-bit field; align both
            // operands before interpreting their raw exponent words.
            let bits = self.bits.max(divisor.bits);
            let target = self.ctx.with_ord_bits(bits);
            let s = self.repack_to_fit(&target)?;
            let d = divisor.repack_to_fit(&target)?;
            return s.divides(&d, big);
        }
        if self.is_empty() {
            return Some(MPoly::zero(&self.ctx));
        }
        let dmax = divisor.max_per_var_small();
        let nmax = self.max_per_var_small();
        for (d, n) in dmax.iter().zip(nmax.iter()) {
            if d > n {
                return None;
            }
        }
        let ctx = &self.ctx;
        // Divisibility is checked in the coefficient ring of the inputs: over
        // Z both operands must be integral and the quotient must be integral;
        // as soon as either input carries a rational, division is exact over Q
        // (where a leading quotient such as 309/721 is legitimate even though
        // both leading coefficients happen to be integers).
        let integer_ring = self.coeffs.iter().all(|c| c.is_integer(big))
            && divisor.coeffs.iter().all(|c| c.is_integer(big));
        if ctx.words_per_exp == 1 {
            // Small integer inputs use the stack-backed linear-merge loop: no
            // hash map and no heap are allocated. Out-of-domain inputs (big or
            // rational coefficients, too many terms) fall through to the
            // packed heap path.
            if integer_ring {
                match self.divides_small(divisor, big) {
                    SmallOutcome::Quotient(q) => return Some(q),
                    SmallOutcome::NotDivisible => return None,
                    SmallOutcome::OutOfDomain => {}
                }
            }
            // Single-word monomials key the remainder map and the heap by a
            // packed `u64`, so the hot loop never hashes or clones a
            // `SmallVec`.
            return self.divides_packed(divisor, integer_ring, big);
        }
        if integer_ring {
            match self.divides_small_wide(divisor, big) {
                SmallOutcome::Quotient(q) => return Some(q),
                SmallOutcome::NotDivisible => return None,
                SmallOutcome::OutOfDomain => {}
            }
        }
        self.divides_general_multiword(divisor, integer_ring, big)
    }

    /// General multi-word division over the coefficient ring (hash map plus a
    /// lazy heap of monomial keys). Kept separate from [`MPoly::divides`] so
    /// the stack-backed wide fast path can be differentially tested against
    /// exactly the code it replaces.
    fn divides_general_multiword(
        &self,
        divisor: &Self,
        integer_ring: bool,
        big: &BigArena,
    ) -> Option<MPoly> {
        let ctx = &self.ctx;
        let (dlead_exp, dlead_coeff) = leading_term(&divisor.exps, &divisor.coeffs, ctx);
        let w = ctx.words_per_exp;
        let mut cur: HashMap<ExpVec, Coeff8> = new_map(self.len() * 2);
        let mut heap: BinaryHeap<HeapTerm<Coeff8>> = BinaryHeap::with_capacity(self.len() * 2);
        for i in 0..self.len() {
            let exp = ExpVec::from_slice(self.exps_of(i));
            cur.insert(exp.clone(), self.coeffs[i]);
            push_heap(ctx, &mut heap, exp, self.coeffs[i]);
        }

        let mut quotient: Vec<(ExpVec, Coeff8)> = Vec::new();
        while let Some((lead_exp, lead_coeff)) = pop_live(ctx, &mut cur, &mut heap, big) {
            if !monomial_divides(ctx, &lead_exp, &dlead_exp) {
                return None;
            }
            let qc = lead_coeff.div(dlead_coeff, big)?;
            if integer_ring && !qc.is_integer(big) {
                return None;
            }
            let mut qexp = exp_vec(w);
            monomial_sub_into(ctx, &lead_exp, &dlead_exp, &mut qexp);
            quotient.push((qexp.clone(), qc));
            // Cancel `qc * qexp * divisor` from the remainder.
            let mut pexp = exp_vec(w);
            for i in 0..divisor.len() {
                monomial_add_into(ctx, &qexp, divisor.exps_of(i), &mut pexp);
                let pc = divisor.coeffs[i].mul(qc, big);
                let new_val = match cur.get(&pexp) {
                    Some(&v) => v.sub(pc, big),
                    None => pc.neg(big),
                };
                if new_val.is_zero(big) {
                    cur.remove(&pexp);
                } else {
                    cur.insert(pexp.clone(), new_val);
                    push_heap(ctx, &mut heap, pexp.clone(), new_val);
                }
            }
        }
        let mut out = MPoly::with_capacity(self.ctx.clone(), quotient.len());
        for (exp, c) in quotient {
            out.push_term(&exp, c);
        }
        Some(out)
    }

    /// Single-word fast path of [`MPoly::divides`]: every monomial is one
    /// packed word, so the remainder map, heap keys and quotient exponents
    /// are plain `u64` values.
    fn divides_packed(&self, divisor: &Self, integer_ring: bool, big: &BigArena) -> Option<MPoly> {
        let ctx = &self.ctx;
        let mask = ctx.cmpmask[0];
        let overflow = ctx.overflow_mask[0];
        let (dlead_exp, dlead_coeff) = leading_term_word(&divisor.exps, &divisor.coeffs, ctx);
        let mut cur: HashMap<u64, Coeff8> = new_map(self.len() * 2);
        let mut heap: BinaryHeap<WordTerm<Coeff8>> = BinaryHeap::with_capacity(self.len() * 2);
        for i in 0..self.len() {
            let exp = self.exps[i];
            cur.insert(exp, self.coeffs[i]);
            heap.push(WordTerm {
                key: exp ^ mask,
                exp,
                coeff: self.coeffs[i],
            });
        }

        let mut quotient: Vec<(u64, Coeff8)> = Vec::new();
        while let Some((lead_exp, lead_coeff)) = pop_live_word(&mut cur, &mut heap, big) {
            if lead_exp.wrapping_sub(dlead_exp) & overflow != 0 {
                return None;
            }
            let qc = lead_coeff.div(dlead_coeff, big)?;
            if integer_ring && !qc.is_integer(big) {
                return None;
            }
            let qexp = lead_exp.wrapping_sub(dlead_exp);
            quotient.push((qexp, qc));
            for i in 0..divisor.len() {
                let pexp = qexp.wrapping_add(divisor.exps[i]);
                let pc = divisor.coeffs[i].mul(qc, big);
                let new_val = match cur.get(&pexp) {
                    Some(&v) => v.sub(pc, big),
                    None => pc.neg(big),
                };
                if new_val.is_zero(big) {
                    cur.remove(&pexp);
                } else {
                    cur.insert(pexp, new_val);
                    heap.push(WordTerm {
                        key: pexp ^ mask,
                        exp: pexp,
                        coeff: new_val,
                    });
                }
            }
        }
        let mut out = MPoly::with_capacity(self.ctx.clone(), quotient.len());
        for (exp, c) in quotient {
            out.push_term(&[exp], c);
        }
        Some(out)
    }
}

/// Outcome of the small-polynomial division fast path.
enum SmallOutcome {
    Quotient(MPoly),
    /// The division is provably inexact (monomial or coefficient mismatch).
    NotDivisible,
    /// Outside the fast path's domain; the general path must run.
    OutOfDomain,
}

/// Largest term counts handled without heap allocation.
const SMALL_DIVIDEND_TERMS: usize = 64;
const SMALL_DIVISOR_TERMS: usize = 32;

impl MPoly {
    /// Stack-backed exact division for small single-word integer polynomials.
    ///
    /// The remainder lives in a sorted `Vec<(exp, coeff)>` (at most 64 + 32
    /// entries for the domain), so the whole long division allocates nothing
    /// except the final quotient; the classical cancellation loop is the same
    /// as [`MPoly::divides_packed`]. Every arithmetic step is `checked`; any
    /// overflow reports `OutOfDomain` so the general path decides.
    fn divides_small(&self, divisor: &Self, big: &BigArena) -> SmallOutcome {
        let ctx = &self.ctx;
        if self.len() > SMALL_DIVIDEND_TERMS || divisor.len() > SMALL_DIVISOR_TERMS {
            return SmallOutcome::OutOfDomain;
        }
        let mask = ctx.cmpmask[0];
        let overflow = ctx.overflow_mask[0];
        let mut rem: SmallVec<[(u64, i64); 96]> = SmallVec::new();
        for i in 0..self.len() {
            let Some(c) = self.coeffs[i].as_small_int() else {
                return SmallOutcome::OutOfDomain;
            };
            rem.push((self.exps[i], c));
        }
        let mut div: SmallVec<[(u64, i64); 48]> = SmallVec::new();
        for i in 0..divisor.len() {
            let Some(c) = divisor.coeffs[i].as_small_int() else {
                return SmallOutcome::OutOfDomain;
            };
            div.push((divisor.exps[i], c));
        }
        // Leading term of the divisor: largest masked key.
        let mut dlead: Option<(u64, i64)> = None;
        for &(e, c) in div.iter() {
            match dlead {
                Some((be, _)) if (e ^ mask) <= (be ^ mask) => {}
                _ => dlead = Some((e, c)),
            }
        }
        let Some((dlead_exp, dlead_c)) = dlead else {
            return SmallOutcome::OutOfDomain;
        };
        if dlead_c == 0 {
            return SmallOutcome::OutOfDomain;
        }
        rem.zym_stable_by_key(|&(e, _)| e ^ mask);
        let mut quot: SmallVec<[(u64, i64); 96]> = SmallVec::new();
        let mut guard = 0usize;
        while let Some(&(lexp, lc)) = rem.last() {
            if lexp.wrapping_sub(dlead_exp) & overflow != 0 {
                return SmallOutcome::NotDivisible;
            }
            if lc % dlead_c != 0 {
                return SmallOutcome::NotDivisible;
            }
            let qc = lc / dlead_c;
            let qexp = lexp.wrapping_sub(dlead_exp);
            quot.push((qexp, qc));
            for &(de, dc) in div.iter() {
                let pe = qexp.wrapping_add(de);
                let pk = pe ^ mask;
                let Some(delta) = qc.checked_mul(dc) else {
                    return SmallOutcome::OutOfDomain;
                };
                match rem.binary_search_by_key(&pk, |&(e, _)| e ^ mask) {
                    Ok(idx) => {
                        let Some(nv) = rem[idx].1.checked_sub(delta) else {
                            return SmallOutcome::OutOfDomain;
                        };
                        if nv == 0 {
                            rem.remove(idx);
                        } else {
                            rem[idx].1 = nv;
                        }
                    }
                    Err(idx) if delta == 0 => {
                        let _ = idx;
                    }
                    Err(idx) => {
                        let Some(nv) = delta.checked_neg() else {
                            return SmallOutcome::OutOfDomain;
                        };
                        rem.insert(idx, (pe, nv));
                    }
                }
            }
            guard += 1;
            if guard > self.len() + divisor.len() + 64 {
                return SmallOutcome::OutOfDomain;
            }
        }
        let mut out = MPoly::with_capacity(ctx.clone(), quot.len());
        for &(e, c) in quot.iter() {
            out.push_term(&[e], Coeff8::from_i128(c as i128, big));
        }
        SmallOutcome::Quotient(out)
    }

    /// Stack-backed exact division for multi-word exponent vectors
    /// (`words_per_exp` 2..=4).
    ///
    /// The single-word path cannot key a hash map or a packed `u64`, but the
    /// same cancellation loop works on `[u64; 4]` keys compared word by word
    /// from the most significant word with the per-word `cmpmask`, so the
    /// factor pipeline (which works in a 64-bit guard-width context) keeps the
    /// zero-allocation path instead of building a `HashMap` per division.
    fn divides_small_wide(&self, divisor: &Self, big: &BigArena) -> SmallOutcome {
        let ctx = &self.ctx;
        let w = ctx.words_per_exp;
        if w < 2 || w > 4 {
            return SmallOutcome::OutOfDomain;
        }
        if self.len() > SMALL_DIVIDEND_TERMS || divisor.len() > SMALL_DIVISOR_TERMS {
            return SmallOutcome::OutOfDomain;
        }
        let mask = &ctx.cmpmask;
        let overflow = &ctx.overflow_mask;
        let key_cmp = |a: &[u64; 4], b: &[u64; 4]| -> std::cmp::Ordering {
            for i in (0..w).rev() {
                let x = a[i] ^ mask[i];
                let y = b[i] ^ mask[i];
                if x != y {
                    return x.cmp(&y);
                }
            }
            std::cmp::Ordering::Equal
        };
        let mut rem: SmallVec<[([u64; 4], i64); 96]> = SmallVec::new();
        for i in 0..self.len() {
            let Some(c) = self.coeffs[i].as_small_int() else {
                return SmallOutcome::OutOfDomain;
            };
            let mut e = [0u64; 4];
            e[..w].copy_from_slice(self.exps_of(i));
            rem.push((e, c));
        }
        let mut div: SmallVec<[([u64; 4], i64); 48]> = SmallVec::new();
        for i in 0..divisor.len() {
            let Some(c) = divisor.coeffs[i].as_small_int() else {
                return SmallOutcome::OutOfDomain;
            };
            let mut e = [0u64; 4];
            e[..w].copy_from_slice(divisor.exps_of(i));
            div.push((e, c));
        }
        // Leading term of the divisor: largest masked key.
        let mut dlead: Option<([u64; 4], i64)> = None;
        for &(e, c) in div.iter() {
            match dlead {
                Some((be, _)) if key_cmp(&e, &be) != std::cmp::Ordering::Greater => {}
                _ => dlead = Some((e, c)),
            }
        }
        let Some((dlead_exp, dlead_c)) = dlead else {
            return SmallOutcome::OutOfDomain;
        };
        if dlead_c == 0 {
            return SmallOutcome::OutOfDomain;
        }
        rem.zym_stable_by(|x, y| key_cmp(&x.0, &y.0));
        let mut quot: SmallVec<[([u64; 4], i64); 96]> = SmallVec::new();
        let mut guard = 0usize;
        while let Some(&(lexp, lc)) = rem.last() {
            let mut qexp = [0u64; 4];
            let mut divides = true;
            for i in 0..w {
                let d = lexp[i].wrapping_sub(dlead_exp[i]);
                if d & overflow[i] != 0 {
                    divides = false;
                    break;
                }
                qexp[i] = d;
            }
            if !divides {
                return SmallOutcome::NotDivisible;
            }
            if lc % dlead_c != 0 {
                return SmallOutcome::NotDivisible;
            }
            let qc = lc / dlead_c;
            quot.push((qexp, qc));
            for &(de, dc) in div.iter() {
                let mut pe = [0u64; 4];
                for i in 0..w {
                    pe[i] = qexp[i].wrapping_add(de[i]);
                }
                let Some(delta) = qc.checked_mul(dc) else {
                    return SmallOutcome::OutOfDomain;
                };
                match rem.binary_search_by(|x| key_cmp(&x.0, &pe)) {
                    Ok(idx) => {
                        let Some(nv) = rem[idx].1.checked_sub(delta) else {
                            return SmallOutcome::OutOfDomain;
                        };
                        if nv == 0 {
                            rem.remove(idx);
                        } else {
                            rem[idx].1 = nv;
                        }
                    }
                    Err(idx) if delta == 0 => {
                        let _ = idx;
                    }
                    Err(idx) => {
                        let Some(nv) = delta.checked_neg() else {
                            return SmallOutcome::OutOfDomain;
                        };
                        rem.insert(idx, (pe, nv));
                    }
                }
            }
            guard += 1;
            if guard > self.len() + divisor.len() + 64 {
                return SmallOutcome::OutOfDomain;
            }
        }
        let mut out = MPoly::with_capacity(ctx.clone(), quot.len());
        for &(e, c) in quot.iter() {
            out.push_term(&e[..w], Coeff8::from_i128(c as i128, big));
        }
        SmallOutcome::Quotient(out)
    }
}

// ----------------------------------------------------------------------
// NmodMPoly: exact multivariate division over Z_p
// ----------------------------------------------------------------------

impl NmodMPoly {
    /// Exact multivariate division over `Z_p`, using the same lazy-heap
    /// cancellation as [`MPoly::divides`].
    ///
    /// # Panics
    ///
    /// Panics when `divisor` is the zero polynomial.
    pub fn divides(&self, divisor: &Self) -> Option<NmodMPoly> {
        assert!(!divisor.is_empty(), "cannot divide by the zero polynomial");
        assert_eq!(self.mod_ctx, divisor.mod_ctx, "moduli must match");
        assert_eq!(
            self.ctx.nvars, divisor.ctx.nvars,
            "dividend and divisor must share a variable count"
        );
        assert_eq!(
            self.ctx.ord, divisor.ctx.ord,
            "dividend and divisor must share a monomial ordering"
        );
        if self.ctx != divisor.ctx {
            let bits = self.bits.max(divisor.bits);
            let target = self.ctx.with_ord_bits(bits);
            let s = self.repack_to_fit(&target)?;
            let d = divisor.repack_to_fit(&target)?;
            return s.divides(&d);
        }
        if self.is_empty() {
            return Some(NmodMPoly::zero(&self.ctx, self.mod_ctx));
        }
        let dmax = divisor.max_per_var_small();
        let nmax = self.max_per_var_small();
        for (d, n) in dmax.iter().zip(nmax.iter()) {
            if d > n {
                return None;
            }
        }
        let ctx = &self.ctx;
        let m = self.mod_ctx;
        if ctx.words_per_exp == 1 {
            return self.divides_packed(divisor);
        }
        let (dlead_exp, dlead_coeff) = leading_term_u64(&divisor.exps, &divisor.coeffs, ctx);
        let Some(dlead_inv) = m.inv(dlead_coeff) else {
            return None;
        };
        let w = ctx.words_per_exp;
        let mut cur: HashMap<ExpVec, u64> = new_map(self.len() * 2);
        let mut heap: BinaryHeap<HeapTerm<u64>> = BinaryHeap::with_capacity(self.len() * 2);
        for i in 0..self.len() {
            let exp = ExpVec::from_slice(self.exps_of(i));
            cur.insert(exp.clone(), self.coeffs[i]);
            push_heap(ctx, &mut heap, exp, self.coeffs[i]);
        }

        let mut quotient: Vec<(ExpVec, u64)> = Vec::new();
        while let Some((lead_exp, lead_coeff)) = pop_live_u64(ctx, &mut cur, &mut heap) {
            if !monomial_divides(ctx, &lead_exp, &dlead_exp) {
                return None;
            }
            let qc = m.mul(lead_coeff, dlead_inv);
            let mut qexp = exp_vec(w);
            monomial_sub_into(ctx, &lead_exp, &dlead_exp, &mut qexp);
            quotient.push((qexp.clone(), qc));
            let mut pexp = exp_vec(w);
            for i in 0..divisor.len() {
                monomial_add_into(ctx, &qexp, divisor.exps_of(i), &mut pexp);
                let pc = m.mul(divisor.coeffs[i], qc);
                let new_val = match cur.get(&pexp) {
                    Some(&v) => m.sub(v, pc),
                    None => m.neg(pc),
                };
                if new_val == 0 {
                    cur.remove(&pexp);
                } else {
                    cur.insert(pexp.clone(), new_val);
                    push_heap(ctx, &mut heap, pexp.clone(), new_val);
                }
            }
        }
        let mut out = NmodMPoly::with_capacity(self.ctx.clone(), m, quotient.len());
        for (exp, c) in quotient {
            if c != 0 {
                out.push_term(&exp, c);
            }
        }
        Some(out)
    }

    /// Single-word fast path of [`NmodMPoly::divides`], see
    /// [`MPoly::divides_packed`].
    fn divides_packed(&self, divisor: &Self) -> Option<NmodMPoly> {
        let ctx = &self.ctx;
        let m = self.mod_ctx;
        let mask = ctx.cmpmask[0];
        let overflow = ctx.overflow_mask[0];
        let (dlead_exp, dlead_coeff) = leading_term_word_u64(&divisor.exps, &divisor.coeffs, ctx);
        let dlead_inv = m.inv(dlead_coeff)?;
        let mut cur: HashMap<u64, u64> = new_map(self.len() * 2);
        let mut heap: BinaryHeap<WordTerm<u64>> = BinaryHeap::with_capacity(self.len() * 2);
        for i in 0..self.len() {
            let exp = self.exps[i];
            cur.insert(exp, self.coeffs[i]);
            heap.push(WordTerm {
                key: exp ^ mask,
                exp,
                coeff: self.coeffs[i],
            });
        }

        let mut quotient: Vec<(u64, u64)> = Vec::new();
        while let Some((lead_exp, lead_coeff)) = pop_live_word_u64(&mut cur, &mut heap) {
            if lead_exp.wrapping_sub(dlead_exp) & overflow != 0 {
                return None;
            }
            let qc = m.mul(lead_coeff, dlead_inv);
            let qexp = lead_exp.wrapping_sub(dlead_exp);
            quotient.push((qexp, qc));
            for i in 0..divisor.len() {
                let pexp = qexp.wrapping_add(divisor.exps[i]);
                let pc = m.mul(divisor.coeffs[i], qc);
                let new_val = match cur.get(&pexp) {
                    Some(&v) => m.sub(v, pc),
                    None => m.neg(pc),
                };
                if new_val == 0 {
                    cur.remove(&pexp);
                } else {
                    cur.insert(pexp, new_val);
                    heap.push(WordTerm {
                        key: pexp ^ mask,
                        exp: pexp,
                        coeff: new_val,
                    });
                }
            }
        }
        let mut out = NmodMPoly::with_capacity(self.ctx.clone(), m, quotient.len());
        for (exp, c) in quotient {
            if c != 0 {
                out.push_term(&[exp], c);
            }
        }
        Some(out)
    }
}

// ----------------------------------------------------------------------
// Univariate Euclidean algorithms over Z_p
// ----------------------------------------------------------------------

/// Dense ascending-degree coefficient vector of a polynomial that is
/// univariate in `var` (all other exponents must be zero).
fn dense_univariate(p: &NmodMPoly, var: usize) -> Vec<u64> {
    let m = p.mod_ctx;
    let ctx = &p.ctx;
    let mut dense: Vec<u64> = Vec::new();
    let mut vars = vec![0u64; ctx.nvars];
    for i in 0..p.len() {
        ctx.unpack(p.exps_of(i), &mut vars);
        let mut deg = 0usize;
        for (v, &e) in vars.iter().enumerate() {
            if v == var {
                deg = e as usize;
            } else {
                assert_eq!(e, 0, "polynomial is not univariate in the chosen variable");
            }
        }
        if dense.len() <= deg {
            dense.resize(deg + 1, 0);
        }
        dense[deg] = m.add(dense[deg], p.coeffs[i]);
    }
    while dense.last() == Some(&0) {
        dense.pop();
    }
    dense
}

fn dense_to_nmod(dense: &[u64], ctx: &MPolyCtx, m: Nmod, var: usize) -> NmodMPoly {
    let mut out = NmodMPoly::with_capacity(ctx.clone(), m, dense.len());
    let mut vars = vec![0u64; ctx.nvars];
    for (deg, &c) in dense.iter().enumerate() {
        if c != 0 {
            vars[var] = deg as u64;
            out.push_term(&ctx.pack(&vars), c);
            vars[var] = 0;
        }
    }
    out.normalize();
    out
}

/// Smallest context (same ordering) that can pack every exponent of `a` and
/// `b` without touching a guard bit, never narrower than either input.
fn univariate_work_ctx(a: &NmodMPoly, b: &NmodMPoly) -> MPolyCtx {
    assert_eq!(
        a.ctx.nvars, b.ctx.nvars,
        "univariate operands must share a variable count"
    );
    assert_eq!(
        a.ctx.ord, b.ctx.ord,
        "univariate operands must share a monomial ordering"
    );
    let mut maxes = a.max_per_var();
    for (m, x) in maxes.iter_mut().zip(b.max_per_var().iter()) {
        *m = (*m).max(*x);
    }
    let need = a.ctx.bits_for_max(&maxes).max(a.ctx.bits).max(b.ctx.bits);
    a.ctx.with_ord_bits(need)
}

/// Univariate division with remainder in `Z_p[x]`, where `x` is `var`.
///
/// Returns `None` when the divisor is zero. The operands are repacked to a
/// width that can hold the quotient/remainder degrees (input contexts may be
/// narrower than an unguarded dense result would need).
pub fn univariate_divrem_in_var(
    a: &NmodMPoly,
    b: &NmodMPoly,
    var: usize,
) -> Option<(NmodMPoly, NmodMPoly)> {
    if b.is_empty() {
        return None;
    }
    let work = univariate_work_ctx(a, b);
    let (a_wide, b_wide);
    let (a, b) = if work.bits != a.ctx.bits || work.bits != b.ctx.bits {
        a_wide = a.repack(work.bits);
        b_wide = b.repack(work.bits);
        (&a_wide, &b_wide)
    } else {
        (a, b)
    };
    let m = a.mod_ctx;
    let mut rem = dense_univariate(a, var);
    let divisor = dense_univariate(b, var);
    let dlead = *divisor.last().expect("non-zero divisor");
    let dlead_inv = m.inv(dlead)?;
    let ddeg = divisor.len() - 1;
    let mut quot = vec![0u64; rem.len().saturating_sub(ddeg)];
    while rem.len() > ddeg {
        let shift = rem.len() - 1 - ddeg;
        let factor = m.mul(*rem.last().unwrap(), dlead_inv);
        quot[shift] = m.add(quot[shift], factor);
        for (i, &c) in divisor.iter().enumerate() {
            let pos = i + shift;
            rem[pos] = m.sub(rem[pos], m.mul(factor, c));
        }
        while rem.last() == Some(&0) {
            rem.pop();
        }
    }
    let ctx = &a.ctx;
    Some((
        dense_to_nmod(&quot, ctx, m, var),
        dense_to_nmod(&rem, ctx, m, var),
    ))
}

/// Univariate GCD in `Z_p[x]`, normalised to monic. Returns the zero
/// polynomial when both inputs are zero.
pub fn univariate_gcd_in_var(a: &NmodMPoly, b: &NmodMPoly, var: usize) -> NmodMPoly {
    let m = a.mod_ctx;
    let da = dense_univariate(a, var);
    let db = dense_univariate(b, var);
    let g = univar_gcd_dense_mod(&da, &db, m);
    dense_to_nmod(&g, &a.ctx, m, var)
}

/// Dense univariate Euclidean GCD over `Z_p`.
///
/// Operands are ascending dense coefficient vectors (trailing zeros absent)
/// and the result is monic. The kernel works directly on `Vec<u64>` scratch
/// buffers, so a recursive multivariate GCD leaf pays no `MPolyCtx`
/// allocation or exponent pack/unpack per Euclid step.
pub fn univar_gcd_dense_mod(a: &[u64], b: &[u64], m: Nmod) -> Vec<u64> {
    let mut r0 = trim_dense(a.to_vec());
    let mut r1 = trim_dense(b.to_vec());
    if r0.is_empty() {
        return monic_dense(&mut r1, m);
    }
    if r1.is_empty() {
        return monic_dense(&mut r0, m);
    }
    // Two spare buffers let every Euclid step write the remainder in place
    // without allocating.
    let mut scratch: Vec<u64> = Vec::new();
    let mut spare: Vec<u64> = Vec::new();
    while !r1.is_empty() {
        dense_rem_into(&r0, &r1, m, &mut scratch);
        std::mem::swap(&mut r0, &mut r1); // r0 <- old divisor
        std::mem::swap(&mut r1, &mut scratch); // r1 <- remainder
        std::mem::swap(&mut scratch, &mut spare); // recycle old r0
    }
    monic_dense(&mut r0, m)
}

fn trim_dense(mut v: Vec<u64>) -> Vec<u64> {
    while v.last() == Some(&0) {
        v.pop();
    }
    v
}

fn monic_dense(r: &mut Vec<u64>, m: Nmod) -> Vec<u64> {
    let Some(&lead) = r.last() else {
        return Vec::new();
    };
    if lead != 1 {
        let inv = m.inv(lead).expect("leading coefficient is invertible");
        for c in r.iter_mut() {
            *c = m.mul(*c, inv);
        }
    }
    std::mem::take(r)
}

/// `out = a mod b` for ascending dense vectors, reusing `out`'s allocation.
fn dense_rem_into(a: &[u64], b: &[u64], m: Nmod, out: &mut Vec<u64>) {
    out.clear();
    out.extend_from_slice(a);
    let db = b.len() - 1;
    if out.len() < b.len() {
        while out.last() == Some(&0) {
            out.pop();
        }
        return;
    }
    let lead_inv = m.inv(b[db]).expect("leading coefficient is invertible");
    let mut i = out.len() - 1;
    loop {
        let f = out[i];
        if f != 0 {
            let q = m.mul(f, lead_inv);
            let off = i - db;
            // Products `q * b[k]` are accumulated in a 128-bit register and
            // reduced by one `mod` per coefficient; the subtraction stays a
            // single conditional reduction.
            for k in 0..db {
                let prod = (q as u128 * b[k] as u128 % m.n as u128) as u64;
                out[off + k] = m.sub(out[off + k], prod);
            }
            out[i] = 0;
        }
        if i == db {
            break;
        }
        i -= 1;
    }
    while out.last() == Some(&0) {
        out.pop();
    }
}

/// Normalises a univariate polynomial to monic form.
pub fn normalize_monic(p: &NmodMPoly, var: usize, m: Nmod) -> NmodMPoly {
    if p.is_empty() {
        return p.clone();
    }
    let dense = dense_univariate(p, var);
    let lead = *dense.last().expect("non-empty");
    let inv = m.inv(lead).expect("leading coefficient is invertible");
    let scaled: Vec<u64> = dense.iter().map(|&c| m.mul(c, inv)).collect();
    dense_to_nmod(&scaled, &p.ctx, m, var)
}

/// Univariate division with remainder in `Z_p[x]` for `nvars == 1`.
pub fn univariate_divrem(a: &NmodMPoly, b: &NmodMPoly) -> Option<(NmodMPoly, NmodMPoly)> {
    assert_eq!(a.ctx.nvars, 1, "expected a univariate context");
    univariate_divrem_in_var(a, b, 0)
}

/// Univariate GCD in `Z_p[x]` for `nvars == 1`, normalised to monic.
pub fn univariate_gcd(a: &NmodMPoly, b: &NmodMPoly) -> NmodMPoly {
    assert_eq!(a.ctx.nvars, 1, "expected a univariate context");
    univariate_gcd_in_var(a, b, 0)
}

// ----------------------------------------------------------------------
// Internal helpers
// ----------------------------------------------------------------------

/// Heap entry for the lazy-cancellation division loop. The coefficient is
/// carried for staleness checks; ordering only uses the masked monomial key
/// (so the heap top is the largest remaining monomial).
struct HeapTerm<C> {
    key: ExpVec,
    exp: ExpVec,
    coeff: C,
}

impl<C> PartialEq for HeapTerm<C> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == CmpOrdering::Equal
    }
}

impl<C> Eq for HeapTerm<C> {}

impl<C> PartialOrd for HeapTerm<C> {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

impl<C> Ord for HeapTerm<C> {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        for w in (0..self.key.len()).rev() {
            match self.key[w].cmp(&other.key[w]) {
                CmpOrdering::Equal => {}
                ord => return ord,
            }
        }
        CmpOrdering::Equal
    }
}

/// Heap entry for the single-word long-division loop. Ordering uses the packed
/// masked monomial key only, mirroring [`HeapTerm`].
struct WordTerm<C> {
    key: u64,
    exp: u64,
    coeff: C,
}

impl<C> PartialEq for WordTerm<C> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl<C> Eq for WordTerm<C> {}

impl<C> PartialOrd for WordTerm<C> {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

impl<C> Ord for WordTerm<C> {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        self.key.cmp(&other.key)
    }
}

fn masked_key(ctx: &MPolyCtx, exp: &[u64]) -> ExpVec {
    exp.iter()
        .zip(ctx.cmpmask.iter())
        .map(|(&e, &m)| e ^ m)
        .collect()
}

fn push_heap<C>(
    ctx: &MPolyCtx,
    heap: &mut std::collections::BinaryHeap<HeapTerm<C>>,
    exp: ExpVec,
    coeff: C,
) {
    let key = masked_key(ctx, &exp);
    heap.push(HeapTerm { key, exp, coeff });
}

/// Finds the largest remaining dividend term, discarding stale heap entries.
fn pop_live(
    ctx: &MPolyCtx,
    cur: &mut HashMap<ExpVec, Coeff8>,
    heap: &mut std::collections::BinaryHeap<HeapTerm<Coeff8>>,
    big: &BigArena,
) -> Option<(ExpVec, Coeff8)> {
    while let Some(top) = heap.pop() {
        match cur.get(&top.exp) {
            Some(&value) if !value.is_zero(big) && value.content_eq(top.coeff, big) => {
                // Keep the coefficient in `cur`: the cancellation pass below
                // subtracts the matching divisor term and removes it when it
                // reaches zero.
                return Some((top.exp, value));
            }
            _ => continue,
        }
    }
    let _ = ctx;
    None
}

fn pop_live_u64(
    ctx: &MPolyCtx,
    cur: &mut HashMap<ExpVec, u64>,
    heap: &mut std::collections::BinaryHeap<HeapTerm<u64>>,
) -> Option<(ExpVec, u64)> {
    while let Some(top) = heap.pop() {
        if let Some(&value) = cur.get(&top.exp) {
            if value != 0 && value == top.coeff {
                return Some((top.exp, value));
            }
        }
    }
    let _ = ctx;
    None
}

/// Pops the largest live term of a single-word remainder.
fn pop_live_word(
    cur: &mut HashMap<u64, Coeff8>,
    heap: &mut std::collections::BinaryHeap<WordTerm<Coeff8>>,
    big: &BigArena,
) -> Option<(u64, Coeff8)> {
    while let Some(top) = heap.pop() {
        match cur.get(&top.exp) {
            Some(&value) if !value.is_zero(big) && value.content_eq(top.coeff, big) => {
                return Some((top.exp, value));
            }
            _ => continue,
        }
    }
    None
}

fn pop_live_word_u64(
    cur: &mut HashMap<u64, u64>,
    heap: &mut std::collections::BinaryHeap<WordTerm<u64>>,
) -> Option<(u64, u64)> {
    while let Some(top) = heap.pop() {
        if let Some(&value) = cur.get(&top.exp) {
            if value != 0 && value == top.coeff {
                return Some((top.exp, value));
            }
        }
    }
    None
}

/// Leading (largest) single-word term of a polynomial.
fn leading_term_word(exps: &[u64], coeffs: &[Coeff8], ctx: &MPolyCtx) -> (u64, Coeff8) {
    let mask = ctx.cmpmask[0];
    let mut best = exps[0];
    let mut best_c = coeffs[0];
    for i in 1..coeffs.len() {
        if (exps[i] ^ mask) > (best ^ mask) {
            best = exps[i];
            best_c = coeffs[i];
        }
    }
    (best, best_c)
}

fn leading_term_word_u64(exps: &[u64], coeffs: &[u64], ctx: &MPolyCtx) -> (u64, u64) {
    let mask = ctx.cmpmask[0];
    let mut best = exps[0];
    let mut best_c = coeffs[0];
    for i in 1..coeffs.len() {
        if (exps[i] ^ mask) > (best ^ mask) {
            best = exps[i];
            best_c = coeffs[i];
        }
    }
    (best, best_c)
}

/// Leading (largest) term of a polynomial in the context ordering.
fn leading_term(exps: &[u64], coeffs: &[Coeff8], ctx: &MPolyCtx) -> (ExpVec, Coeff8) {
    let w = ctx.words_per_exp;
    let mut best = ExpVec::from_slice(&exps[0..w]);
    let mut best_c = coeffs[0];
    for i in 1..coeffs.len() {
        let e = &exps[i * w..(i + 1) * w];
        if monomial_cmp(ctx, e, &best) == CmpOrdering::Greater {
            best = ExpVec::from_slice(e);
            best_c = coeffs[i];
        }
    }
    (best, best_c)
}

fn leading_term_u64(exps: &[u64], coeffs: &[u64], ctx: &MPolyCtx) -> (ExpVec, u64) {
    let w = ctx.words_per_exp;
    let mut best = ExpVec::from_slice(&exps[0..w]);
    let mut best_c = coeffs[0];
    for i in 1..coeffs.len() {
        let e = &exps[i * w..(i + 1) * w];
        if monomial_cmp(ctx, e, &best) == CmpOrdering::Greater {
            best = ExpVec::from_slice(e);
            best_c = coeffs[i];
        }
    }
    (best, best_c)
}

use zym_core::sort::ZymSort;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::{MPolyCtx, Ordering as MonoOrder};

    fn test_arena() -> zym_core::Arena {
        zym_core::Arena::new(4)
    }

    #[test]
    fn divides_simple_multivariate() {
        let ctx = MPolyCtx::new(2, MonoOrder::Lex);
        let big = BigArena::new();
        let arena = test_arena();
        // (x + y) * (x - y) = x^2 - y^2, divided by x + y.
        let mut g = MPoly::new(ctx.clone());
        g.push_term(&ctx.pack(&[1, 0]), Coeff8::from_small_int_const(1));
        g.push_term(&ctx.pack(&[0, 1]), Coeff8::from_small_int_const(1));
        let mut p = MPoly::new(ctx.clone());
        p.push_term(&ctx.pack(&[1, 0]), Coeff8::from_small_int_const(1));
        p.push_term(&ctx.pack(&[0, 1]), Coeff8::from_small_int_const(-1));
        let prod = crate::mul::mul_johnson(&g, &p, &arena);
        let q = prod.divides(&g, &big).expect("exact division");
        assert_eq!(q.len(), p.len());
        let mut q_sorted = q.clone();
        q_sorted.normalize(&arena);
        assert!(q_sorted.divides(&p, &big).is_some());
    }

    #[test]
    fn divides_rejects_non_multiple() {
        let ctx = MPolyCtx::new(2, MonoOrder::Lex);
        let big = BigArena::new();
        let mut g = MPoly::new(ctx.clone());
        g.push_term(&ctx.pack(&[1, 0]), Coeff8::from_small_int_const(1));
        g.push_term(&ctx.pack(&[0, 1]), Coeff8::from_small_int_const(1));
        let mut f = MPoly::new(ctx.clone());
        f.push_term(&ctx.pack(&[1, 0]), Coeff8::from_small_int_const(1));
        f.push_term(&ctx.pack(&[0, 1]), Coeff8::from_small_int_const(2));
        assert!(f.divides(&g, &big).is_none());
    }

    /// The stack-backed small-polynomial division must agree with the general
    /// heap-based path on every input: same quotient when divisible, same
    /// rejection otherwise.
    #[test]
    fn small_divides_matches_general_path() {
        let arena = test_arena();
        let big = BigArena::new();
        let ctx = MPolyCtx::new(2, MonoOrder::Lex);
        struct Lcg(u64);
        impl Lcg {
            fn next(&mut self) -> u64 {
                self.0 = self
                    .0
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                self.0 >> 33
            }
            fn range(&mut self, lo: i64, hi: i64) -> i64 {
                lo + (self.next() % (hi - lo + 1) as u64) as i64
            }
        }
        let mut rng = Lcg(0xD1FF_5A11);
        let mut divisible = 0usize;
        let mut rejected = 0usize;
        for _ in 0..500 {
            let mk = |rng: &mut Lcg, terms: usize, max_exp: u64| {
                let mut p = MPoly::zero(&ctx);
                for _ in 0..terms {
                    let e = [rng.next() % (max_exp + 1), rng.next() % (max_exp + 1)];
                    let c = rng.range(-4, 4);
                    if c != 0 {
                        p.push_term(&ctx.pack(&e), Coeff8::from_i128(c as i128, &big));
                    }
                }
                p.normalize(&arena);
                p
            };
            let gt = 1 + (rng.next() % 3) as usize;
            let ht = 1 + (rng.next() % 3) as usize;
            let g = mk(&mut rng, gt, 3);
            let h = mk(&mut rng, ht, 3);
            if g.is_empty() || h.is_empty() {
                continue;
            }
            let prod = crate::mul::mul_johnson(&g, &h, &arena);
            for (dividend, divisor) in [(&prod, &g), (&g, &prod), (&prod, &h)] {
                let fast = dividend.divides_small(divisor, &big);
                let general = dividend.divides_packed(divisor, true, &big);
                match (fast, general) {
                    (SmallOutcome::Quotient(a), Some(b)) => {
                        let mut a = a;
                        a.normalize(&arena);
                        let mut b = b;
                        b.normalize(&arena);
                        assert_eq!(a, b, "quotient mismatch");
                        divisible += 1;
                    }
                    (SmallOutcome::NotDivisible, None) => rejected += 1,
                    (SmallOutcome::OutOfDomain, _) => {}
                    (fast, general) => panic!(
                        "disagreement: fast={:?} general={:?}",
                        match fast {
                            SmallOutcome::Quotient(_) => "q",
                            SmallOutcome::NotDivisible => "nd",
                            SmallOutcome::OutOfDomain => "ood",
                        },
                        general.is_some()
                    ),
                }
            }
        }
        assert!(divisible > 100, "exercised the fast path: {divisible}");
        assert!(rejected > 10, "exercised the rejection path: {rejected}");
    }

    #[test]
    fn wide_divides_matches_general_path() {
        // The factor pipeline runs in a 64-bit guard-width context, so every
        // exponent vector spans several words. Check the stack-backed path
        // against the hash-map path in both 2-word and 3-word contexts.
        let arena = test_arena();
        let big = BigArena::new();
        struct Lcg(u64);
        impl Lcg {
            fn next(&mut self) -> u64 {
                self.0 = self
                    .0
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                self.0 >> 33
            }
            fn range(&mut self, lo: i64, hi: i64) -> i64 {
                lo + (self.next() % (hi - lo + 1) as u64) as i64
            }
        }
        for (nvars, ord) in [
            (2usize, MonoOrder::Lex),
            (3usize, MonoOrder::Lex),
            (3usize, MonoOrder::DegRevLex),
        ] {
            let ctx = MPolyCtx::with_bits(nvars, ord, 64);
            assert!(ctx.words_per_exp >= 2);
            let mut rng = Lcg(0xC0FF_EE00 ^ nvars as u64);
            let mut divisible = 0usize;
            let mut rejected = 0usize;
            for _ in 0..300 {
                let mk = |rng: &mut Lcg, terms: usize, max_exp: u64| {
                    let mut p = MPoly::zero(&ctx);
                    for _ in 0..terms {
                        let e: Vec<u64> = (0..nvars).map(|_| rng.next() % (max_exp + 1)).collect();
                        let c = rng.range(-4, 4);
                        if c != 0 {
                            p.push_term(&ctx.pack(&e), Coeff8::from_i128(c as i128, &big));
                        }
                    }
                    p.normalize(&arena);
                    p
                };
                let gt = 1 + (rng.next() % 3) as usize;
                let ht = 1 + (rng.next() % 3) as usize;
                let g = mk(&mut rng, gt, 3);
                let h = mk(&mut rng, ht, 3);
                if g.is_empty() || h.is_empty() {
                    continue;
                }
                let prod = crate::mul::mul_johnson(&g, &h, &arena);
                for (dividend, divisor) in [(&prod, &g), (&g, &prod), (&prod, &h)] {
                    let fast = dividend.divides_small_wide(divisor, &big);
                    let general = dividend.divides_general_multiword(divisor, true, &big);
                    match (fast, general) {
                        (SmallOutcome::Quotient(a), Some(b)) => {
                            let mut a = a;
                            a.normalize(&arena);
                            let mut b = b;
                            b.normalize(&arena);
                            assert_eq!(a, b, "wide quotient mismatch (nvars={nvars})");
                            divisible += 1;
                        }
                        (SmallOutcome::NotDivisible, None) => rejected += 1,
                        (SmallOutcome::OutOfDomain, _) => {}
                        (fast, general) => panic!(
                            "wide disagreement: fast={:?} general={:?} nvars={nvars} ord={ord:?} \
                             dividend={dividend:?} divisor={divisor:?}",
                            match fast {
                                SmallOutcome::Quotient(_) => "q",
                                SmallOutcome::NotDivisible => "nd",
                                SmallOutcome::OutOfDomain => "ood",
                            },
                            general.is_some()
                        ),
                    }
                }
            }
            assert!(
                divisible > 60,
                "exercised the wide fast path: {divisible} (nvars={nvars})"
            );
            assert!(
                rejected > 5,
                "exercised the wide rejection path: {rejected}"
            );
        }
    }

    #[test]
    fn univariate_division_and_gcd() {
        let m = Nmod::new(998_244_353);
        let ctx = MPolyCtx::new(1, MonoOrder::DegRevLex);
        let mk = |terms: &[(u64, u64)]| {
            let mut p = NmodMPoly::new(ctx.clone(), m);
            for &(e, c) in terms {
                p.push_term(&ctx.pack(&[e]), c);
            }
            p
        };
        // (x + 1)(x + 2) = x^2 + 3x + 2
        let a = mk(&[(1, 1), (0, 1)]);
        let b = mk(&[(1, 1), (0, 2)]);
        let prod = crate::mul::mul_johnson_nmod(&a, &b);
        let (q, r) = univariate_divrem(&prod, &a).unwrap();
        assert!(r.is_empty());
        assert_eq!(q.len(), 2);
        let g = univariate_gcd(&a, &b);
        assert_eq!(g.len(), 1);
        assert_eq!(g.coeffs[0], 1);

        let common = mk(&[(1, 1), (0, 1)]);
        let prod_a = crate::mul::mul_johnson_nmod(&a, &common);
        let prod_b = crate::mul::mul_johnson_nmod(&b, &common);
        let g2 = univariate_gcd(&prod_a, &prod_b);
        assert_eq!(g2.len(), 2);
        // Monic normalisation: x + 1.
        assert_eq!(g2.coeffs.last().copied(), Some(1));
    }
}
