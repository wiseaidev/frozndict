// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! # Standard Trait Implementations
//!
//! Provides [`Default`], [`Hash`], [`PartialEq`], [`Eq`], and [`Index`] for
//! [`FrozenMap`](super::FrozenMap).
//!
//! All equality checks short-circuit in O(1) via the pre-computed aggregate
//! hash before falling through to O(n) element-wise comparison. This provides
//! fast rejection for unequal maps while maintaining correct equality semantics.
//!
//! ## Performance Characteristics
//!
//! - `Hash` trait: O(1) - returns the pre-computed aggregate hash
//! - `PartialEq` trait: O(1) on hash/length mismatch, O(n) on potential equality
//! - `Index` trait: O(1) amortised via the probe table
//! - `Default` trait: O(1) - returns an empty map

use super::FrozenMap;
use core::borrow::Borrow;
use core::hash::{Hash, Hasher};
use core::ops::Index;

impl<K, V> Default for FrozenMap<K, V>
where
    K: Ord + Hash,
    V: Hash,
{
    /// Returns an empty [`FrozenMap`].
    ///
    /// Equivalent to `FrozenMap::new(core::iter::empty())`.
    ///
    /// # Returns
    ///
    /// An empty [`FrozenMap`] with no entries.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    /// use std::default::Default;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::default();
    /// assert_eq!(map.len(), 0);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1) - allocates one power-of-two probe table of minimum size (8 slots)
    fn default() -> Self {
        Self::new(core::iter::empty())
    }
}

impl<K, V> Hash for FrozenMap<K, V> {
    /// Feeds the pre-computed aggregate map hash into `state`.
    ///
    /// The aggregate hash was computed at construction time from all
    /// `(key_hash × MIX_KEY) ^ (val_hash × MIX_VAL)` contributions, so this
    /// is a single `write_u64` call regardless of map size.
    ///
    /// # Hash Independence
    ///
    /// The aggregate hash is insertion-order-independent: maps with the same
    /// key-value pairs in different orders produce identical hashes.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) - single write of the pre-computed hash
    /// - **Space**: O(1)
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

impl<K, V> PartialEq for FrozenMap<K, V>
where
    K: Ord + Hash,
    V: Hash + PartialEq,
{
    /// Returns `true` if the two maps contain the same key/value pairs, regardless of insertion order.
    ///
    /// Short-circuits in O(1) when lengths or pre-computed aggregate hashes differ.
    /// Otherwise it looks up each key in the other map and compares the corresponding values.
    ///
    /// # Returns
    ///
    /// `true` if both maps have identical key-value pairs, `false` otherwise.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let a: FrozenMap<&str, i32> = FrozenMap::new([("a", 1), ("b", 2)]);
    /// let b: FrozenMap<&str, i32> = FrozenMap::new([("b", 2), ("a", 1)]);
    /// assert_eq!(a, b);  // insertion order doesn't matter
    ///
    /// let c: FrozenMap<&str, i32> = FrozenMap::new([("a", 99)]);
    /// assert_ne!(a, c);  // different value
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) on hash/length mismatch; O(n) on potential equality
    /// - **Space**: O(1)
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() || self.hash != other.hash {
            return false;
        }

        self.items().all(|(key, value)| {
            other
                .find_idx(key)
                .is_some_and(|idx| value == &other.vals[idx])
        })
    }
}

impl<K, V> Eq for FrozenMap<K, V>
where
    K: Ord + Hash,
    V: Eq + Hash,
{
}

impl<K, V, Q> Index<&Q> for FrozenMap<K, V>
where
    K: Borrow<Q> + Ord + Hash,
    Q: Hash + Eq + Ord + ?Sized,
    V: Hash,
{
    type Output = V;

    /// Returns a reference to the value for `key`.
    ///
    /// # Arguments
    ///
    /// * `key` - The key to look up
    ///
    /// # Returns
    ///
    /// A reference to the value associated with the key.
    ///
    /// # Panics
    ///
    /// Panics with `"key not found in FrozenMap"` if `key` is absent.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1)]);
    /// assert_eq!(map["a"], 1);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortised via [`get`]
    /// - **Space**: O(1)
    #[inline]
    fn index(&self, key: &Q) -> &V {
        self.get(key).expect("key not found in FrozenMap")
    }
}
