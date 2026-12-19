// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! # Iteration Traits
//!
//! Provides [`IntoIterator`] (consuming and borrowing) and [`FromIterator`]
//! implementations for [`FrozenMap`](super::FrozenMap).
//!
//! All iterators traverse the ordered `keys` / `vals` slices using the Structure-of-Arrays
//! layout, which provides cache-friendly sequential memory access and O(n) iteration
//! time without pointer chasing.
//!
//! ## Iterator Types
//!
//! - `IntoIterator for FrozenMap<K, V>`: Consuming iterator that takes ownership and
//!   yields `(K, V)` pairs
//! - `IntoIterator for &FrozenMap<K, V>`: Borrowing iterator that yields `(&K, &V)` pairs
//! - `FromIterator`: Builds a `FrozenMap` from an iterator of `(K, V)` pairs
//!
//! ## See Also
//!
//! - [Iterator pattern - Wikipedia](https://en.wikipedia.org/wiki/Iterator_pattern) - Design pattern for sequential access
//! - [Structure of Arrays - Wikipedia](https://en.wikipedia.org/wiki/AoS_and_SoA) - Cache-friendly data layout

use super::FrozenMap;
use alloc::vec::Vec;
use core::hash::Hash;
use core::slice;

/// Consuming iterator over `FrozenMap` key-value pairs.
///
/// Takes ownership of the map's internal vectors and yields `(K, V)` pairs
/// in insertion order.
///
/// # Type Parameters
///
/// * `K` - Key type
/// * `V` - Value type
pub struct IntoPairsIter<K, V> {
    keys: alloc::vec::IntoIter<K>,
    vals: alloc::vec::IntoIter<V>,
}

impl<K, V> Iterator for IntoPairsIter<K, V> {
    type Item = (K, V);

    fn next(&mut self) -> Option<Self::Item> {
        Some((self.keys.next()?, self.vals.next()?))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.keys.size_hint()
    }
}

impl<K, V> ExactSizeIterator for IntoPairsIter<K, V> {
    fn len(&self) -> usize {
        self.keys.len()
    }
}

impl<K, V> IntoIterator for FrozenMap<K, V> {
    type Item = (K, V);
    type IntoIter = IntoPairsIter<K, V>;

    /// Consumes the map, returning an iterator of `(key, value)` pairs in insertion order.
    ///
    /// This takes ownership of the map and its internal storage, converting the boxed
    /// slices into vectors for iteration.
    ///
    /// # Returns
    ///
    /// An iterator that yields `(K, V)` pairs in insertion order.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1), ("b", 2)]);
    /// let pairs: Vec<_> = map.into_iter().collect();
    /// assert_eq!(pairs, vec![("a", 1), ("b", 2)]);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - conversion from boxed slices to vectors
    /// - **Space**: O(1) - reuses existing storage
    fn into_iter(self) -> Self::IntoIter {
        IntoPairsIter {
            keys: Vec::from(self.keys).into_iter(),
            vals: Vec::from(self.vals).into_iter(),
        }
    }
}

impl<'a, K, V> IntoIterator for &'a FrozenMap<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = core::iter::Zip<slice::Iter<'a, K>, slice::Iter<'a, V>>;

    /// Returns a borrowing iterator of `(&key, &value)` pairs in insertion order.
    ///
    /// This creates a zipped iterator over the parallel key and value slices,
    /// requiring no allocation and providing direct memory access.
    ///
    /// # Returns
    ///
    /// A zipped iterator that yields `(&K, &V)` pairs in insertion order.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1), ("b", 2)]);
    /// for (k, v) in &map {
    ///     println!("{}: {}", k, v);
    /// }
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) to iterate all items
    /// - **Space**: O(1) - borrows the existing slices without allocation
    fn into_iter(self) -> Self::IntoIter {
        self.keys.iter().zip(self.vals.iter())
    }
}

impl<K, V> FromIterator<(K, V)> for FrozenMap<K, V>
where
    K: Ord + Hash,
    V: Hash,
{
    /// Builds a [`FrozenMap`] from an iterator of `(key, value)` pairs.
    ///
    /// Delegates to [`FrozenMap::new`], so duplicate keys are resolved with
    /// last-write-wins semantics and the aggregate hash is pre-computed.
    ///
    /// # Type Parameters
    ///
    /// * `I` - Iterator type yielding `(K, V)` pairs
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] containing all key-value pairs from the iterator.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    /// use std::iter::FromIterator;
    ///
    /// let pairs = vec![("a", 1), ("b", 2)];
    /// let map: FrozenMap<&str, i32> = FrozenMap::from_iter(pairs);
    /// assert_eq!(map["a"], 1);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - delegated to [`FrozenMap::new`]
    /// - **Space**: O(n) - allocation for the new map
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        Self::new(iter)
    }
}
