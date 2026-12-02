//! Sort adapters shared by the engine crates.
//!
//! `slice::sort_by*` is generic over the comparator closure, so every call site
//! with a distinct closure type instantiates a fresh copy of the (large)
//! stable/unstable sort machinery. On `wasm32` this produced ~411 KB of
//! `core::slice::sort*` code across 36 stable-quicksort and 19
//! unstable-quicksort instantiations.
//!
//! On `wasm32` every adapter below sorts a `Vec<u32>` permutation instead. The
//! comparator is erased to `&mut dyn FnMut(u32, u32) -> Ordering`, so the whole
//! module shares **one** `sort_unstable_by::<u32, &mut dyn FnMut…>`
//! instantiation regardless of the element type or closure. Stable adapters
//! add the original index as the final tie-breaker (exactly the ordering a
//! stable sort produces) and apply the permutation in place.
//!
//! Native targets keep the original `sort_by`/`sort_by_key` calls with the
//! concrete closure, so their codegen and inlining are unchanged.

use core::cmp::Ordering;

use smallvec::SmallVec;

/// Sorts at or below this length use a direct insertion sort.
const SMALL_SORT: usize = 16;

/// `sort_by`-family adapters with a target-dependent comparator dispatch.
pub trait ZymSort<T> {
    /// Stable sort by comparator.
    fn zym_stable_by<F>(&mut self, cmp: F)
    where
        F: FnMut(&T, &T) -> Ordering;

    /// Unstable sort by comparator.
    fn zym_unstable_by<F>(&mut self, cmp: F)
    where
        F: FnMut(&T, &T) -> Ordering;

    /// Stable sort by key.
    fn zym_stable_by_key<F, K>(&mut self, key: F)
    where
        F: FnMut(&T) -> K,
        K: Ord;

    /// Unstable sort by key.
    fn zym_unstable_by_key<F, K>(&mut self, key: F)
    where
        F: FnMut(&T) -> K,
        K: Ord;

    /// Stable sort with cached keys.
    fn zym_stable_by_cached_key<F, K>(&mut self, key: F)
    where
        F: FnMut(&T) -> K,
        K: Ord;
}

/// Applies `perm[new] = old` in place, consuming the permutation.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn apply_permutation<T>(values: &mut [T], perm: &mut [u32]) {
    for i in 0..perm.len() {
        if perm[i] as usize == i {
            continue;
        }
        let mut j = i;
        loop {
            let p = perm[j] as usize;
            perm[j] = j as u32;
            if p == i {
                break;
            }
            values.swap(j, p);
            j = p;
        }
    }
}

/// Sorts `values` through a `u32` index permutation with an erased comparator.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn sort_indices<T, F>(values: &mut [T], stable: bool, mut cmp: F)
where
    F: FnMut(&T, &T) -> Ordering,
{
    let n = values.len();
    if n <= 1 {
        return;
    }
    if n <= SMALL_SORT {
        // Direct insertion sort: avoids the permutation buffer and the
        // indirect sort call for the many tiny sorts in the symbolic paths.
        for i in 1..n {
            let mut j = i;
            while j > 0 && cmp(&values[j - 1], &values[j]) == Ordering::Greater {
                values.swap(j - 1, j);
                j -= 1;
            }
        }
        return;
    }
    let mut perm: SmallVec<[u32; 32]> = (0..n as u32).collect();
    {
        let values: &[T] = values;
        let mut erased = |a: &u32, b: &u32| -> Ordering {
            let ord = cmp(&values[*a as usize], &values[*b as usize]);
            if stable && ord == Ordering::Equal {
                a.cmp(b)
            } else {
                ord
            }
        };
        perm.sort_unstable_by(&mut erased as &mut dyn FnMut(&u32, &u32) -> Ordering);
    }
    apply_permutation(values, &mut perm);
}

/// Sorts `values` through a `u32` index permutation using precomputed keys.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn sort_indices_by_keys<T, K: Ord>(values: &mut [T], keys: &[K], stable: bool) {
    let n = values.len();
    if n <= 1 {
        return;
    }
    let mut perm: SmallVec<[u32; 32]> = (0..n as u32).collect();
    if n <= SMALL_SORT {
        // Insertion sort over the index permutation: no heap buffer and no
        // indirect sort call for the many tiny sorts in the symbolic paths.
        for i in 1..n {
            let mut j = i;
            while j > 0
                && keys[perm[j - 1] as usize].cmp(&keys[perm[j] as usize]) == Ordering::Greater
            {
                perm.swap(j - 1, j);
                j -= 1;
            }
        }
        apply_permutation(values, &mut perm);
        return;
    }
    {
        let mut erased = |a: &u32, b: &u32| -> Ordering {
            let ord = keys[*a as usize].cmp(&keys[*b as usize]);
            if stable && ord == Ordering::Equal {
                a.cmp(b)
            } else {
                ord
            }
        };
        perm.sort_unstable_by(&mut erased as &mut dyn FnMut(&u32, &u32) -> Ordering);
    }
    apply_permutation(values, &mut perm);
}

#[allow(unused_mut)]
impl<T> ZymSort<T> for [T] {
    #[inline(always)]
    fn zym_stable_by<F>(&mut self, cmp: F)
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        #[cfg(target_arch = "wasm32")]
        {
            sort_indices(self, true, cmp);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.sort_by(cmp);
        }
    }

    #[inline(always)]
    fn zym_unstable_by<F>(&mut self, cmp: F)
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        #[cfg(target_arch = "wasm32")]
        {
            sort_indices(self, false, cmp);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.sort_unstable_by(cmp);
        }
    }

    #[inline(always)]
    fn zym_stable_by_key<F, K>(&mut self, key: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        #[cfg(target_arch = "wasm32")]
        {
            let mut key = key;
            sort_indices(self, true, |a, b| key(a).cmp(&key(b)));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.sort_by_key(key);
        }
    }

    #[inline(always)]
    fn zym_unstable_by_key<F, K>(&mut self, key: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        #[cfg(target_arch = "wasm32")]
        {
            let mut key = key;
            sort_indices(self, false, |a, b| key(a).cmp(&key(b)));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.sort_unstable_by_key(key);
        }
    }

    #[inline(always)]
    fn zym_stable_by_cached_key<F, K>(&mut self, mut key: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        #[cfg(target_arch = "wasm32")]
        {
            let keys: SmallVec<[K; 8]> = self.iter().map(&mut key).collect();
            sort_indices_by_keys(self, &keys, true);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.sort_by_cached_key(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<(i32, i32)> {
        // Duplicate keys force the stable tie-breaker to be exercised.
        let mut v = Vec::new();
        let mut seed = 0x1234_5678u32;
        for i in 0..257 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            v.push(((seed % 7) as i32, i));
        }
        v
    }

    #[test]
    fn index_stable_sort_matches_std_stable_sort() {
        let expected = {
            let mut v = sample();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v
        };
        let mut got = sample();
        sort_indices(&mut got, true, |a, b| a.0.cmp(&b.0));
        assert_eq!(got, expected);
    }

    #[test]
    fn index_cached_key_sort_matches_std_cached_key_sort() {
        let mut expected = sample();
        expected.sort_by_cached_key(|x| x.0);
        let mut got = sample();
        let keys: Vec<i32> = got.iter().map(|x| x.0).collect();
        sort_indices_by_keys(&mut got, &keys, true);
        assert_eq!(got, expected);
    }

    #[test]
    fn index_unstable_sort_matches_std_unstable_keys() {
        let expected = {
            let mut v = sample();
            v.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            v
        };
        let mut got = sample();
        sort_indices(&mut got, false, |a, b| a.0.cmp(&b.0));
        let expected_keys: Vec<i32> = expected.iter().map(|x| x.0).collect();
        let got_keys: Vec<i32> = got.iter().map(|x| x.0).collect();
        assert_eq!(got_keys, expected_keys);
    }
}
