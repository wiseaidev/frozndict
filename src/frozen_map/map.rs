// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! # Core Map Type
//!
//! Defines [`FrozenMap<K, V>`]: a fully immutable, insertion-ordered flat key-value
//! store with O(1) amortised lookup and O(n) cache-friendly iteration.
//!
//! ## Construction
//!
//! All entry points (`new`, `fromkeys`) preserve first-insertion order and
//! resolve duplicates with last-write-wins semantics. Construction:
//!
//! 1. Collect all `(key, value)` pairs
//! 2. Detect and resolve duplicate keys (keeping first key, last value)
//! 3. Hash each key with `AHasher` and each value
//! 4. Compute aggregate hash via XOR of mixed contributions
//! 5. Build the open-addressing probe table with linear probing
//!
//! ## Lookup
//!
//! [`find_idx`](FrozenMap::find_idx) implements linear probing:
//!
//! ```text
//! h = AHasher(key)
//! slot = h % capacity
//! loop:
//!   if table[slot].hash == EMPTY: not found
//!   if table[slot].hash == h && keys[table[slot].idx] == key: found
//!   slot = (slot + 1) & (capacity - 1)
//! ```
//!
//! With load factor ≤ 0.5, expected probe length is ≤ 2 slots.
//!
//! ## Functional Updates
//!
//! Methods `merge`, `with`, `without`, `intersection`, `union`, and
//! `difference` all return new [`FrozenMap`] instances: no mutation of
//! any existing map ever occurs. This is the core of the immutable
//! functional programming pattern-each operation produces a new value
//! without affecting the original.
//!
//! ## See Also
//!
//! - [Linear probing - Wikipedia](https://en.wikipedia.org/wiki/Open_addressing) - Probe sequence theory
//! - [AHasher documentation](https://docs.rs/ahash) - Non-cryptographic hasher used for fast hashing
//! - [Persistent data structure - Wikipedia](https://en.wikipedia.org/wiki/Persistent_data_structure) - Pattern of functional updates

use super::slot::{EMPTY, MIX_KEY, MIX_VAL, Slot, probe_capacity, table_insert};
use ahash::{AHasher, RandomState};
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::borrow::Borrow;
use core::hash::{BuildHasher, Hash, Hasher};
use core::slice;
use std::collections::HashMap;
use std::sync::LazyLock;

static RANDOM_STATE: LazyLock<RandomState> =
    LazyLock::new(|| RandomState::with_seed(0x9e3779b97f4a7c15));

#[inline(always)]
fn create_hasher() -> AHasher {
    RANDOM_STATE.build_hasher()
}

/// A fully immutable, hashable flat key-value store.
///
/// [`FrozenMap`] uses a Structure-of-Arrays (SoA) layout for optimal cache locality:
/// keys and values are stored in separate parallel slices rather than as `(K, V)` tuples.
/// This eliminates pointer indirection during iteration and enables SIMD-friendly access.
///
/// # Layout
///
/// ```text
/// ┌─────────────────────────────────────────────────────────┐
/// │ FrozenMap<K, V>                                         │
/// ├─────────────────────────────────────────────────────────┤
/// │ keys:  Box<[K]>      ← insertion-ordered; sequential iteration │
/// │ vals:  Box<[V]>      ← parallel to keys; same index maps to value  │
/// │ table: Box<[Slot]>   ← open-addressing probe table; power-of-two │
/// │ hash:  u64           ← pre-computed aggregate for O(1) equals/hash │
/// └─────────────────────────────────────────────────────────┘
/// ```
///
/// # Deduplication
///
/// Duplicate keys are resolved by **last-write-wins** semantics: the first key object
/// and its insertion position are retained, but the value is replaced with the last
/// one encountered.
///
/// # Type Parameters
///
/// * `K` - Key type, must implement `Ord` and `Hash`
/// * `V` - Value type, must implement `Hash`
///
/// # Examples
///
/// ```rust
/// use frozendict::frozen_map::FrozenMap;
///
/// let map: FrozenMap<&str, i32> = FrozenMap::new([("b", 2), ("a", 1)]);
/// assert_eq!(map["a"], 1);
/// assert_eq!(map.len(), 2);
/// ```
#[derive(Clone)]
pub struct FrozenMap<K, V> {
    /// Insertion-ordered key slice: iterated sequentially for O(n) traversal.
    pub keys: Box<[K]>,

    /// Value slice parallel to `keys`. The value at index `i` corresponds to
    /// the key at `keys[i]`.
    pub vals: Box<[V]>,

    /// Open-addressing probe table. Capacity is always a power-of-two
    /// ≥ `2 × keys.len()` so load factor ≤ 0.5.
    pub table: Box<[Slot]>,

    /// Pre-computed aggregate hash (insertion-order-independent XOR of mixed pairs).
    /// Computed as `XOR of (key_hash × MIX_KEY ^ value_hash × MIX_VAL)` for all entries.
    pub hash: u64,
}

impl<K, V> FrozenMap<K, V>
where
    K: Ord + Hash,
    V: Hash,
{
    /// Constructs a new [`FrozenMap`] from an iterator of `(key, value)` pairs.
    ///
    /// Duplicate keys are resolved by **last-write-wins** semantics: the first key object
    /// and its insertion position are retained, but the value is replaced with the last
    /// one encountered. Construction is O(n) (hash + table build).
    ///
    /// # Arguments
    ///
    /// * `entries` - An iterator of `(key, value)` pairs
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] containing the unique key-value pairs.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("z", 26), ("a", 1)]);
    /// assert_eq!(map["a"], 1);
    /// assert_eq!(map["z"], 26);
    ///
    /// // Duplicate keys: last value wins
    /// let dup: FrozenMap<&str, i32> = FrozenMap::new([("x", 1), ("x", 99)]);
    /// assert_eq!(dup["x"], 99);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - hashing all entries, deduplication, and table construction
    /// - **Space**: O(n) - allocation for keys, values, probe table
    pub fn new(entries: impl IntoIterator<Item = (K, V)>) -> Self {
        let pairs: Vec<(K, V)> = entries.into_iter().collect();

        if pairs.is_empty() {
            let cap = probe_capacity(0);
            return Self {
                keys: Box::new([]),
                vals: Box::new([]),
                table: vec![
                    Slot {
                        hash: EMPTY,
                        idx: 0
                    };
                    cap
                ]
                .into_boxed_slice(),
                hash: 0,
            };
        }

        let n = pairs.len();
        let mut keys: Vec<K> = Vec::with_capacity(n);
        let mut vals: Vec<V> = Vec::with_capacity(n);
        let mut key_hashes: Vec<u64> = Vec::with_capacity(n);
        let mut indices_by_hash: HashMap<u64, Vec<usize>> = HashMap::with_capacity(n);

        for (key, value) in pairs {
            let mut hasher = create_hasher();
            key.hash(&mut hasher);
            let key_hash = hasher.finish();

            let duplicate_idx = indices_by_hash
                .get(&key_hash)
                .and_then(|indices| indices.iter().copied().find(|&idx| keys[idx] == key));

            if let Some(idx) = duplicate_idx {
                vals[idx] = value;
                continue;
            }

            let idx = keys.len();
            keys.push(key);
            vals.push(value);
            key_hashes.push(key_hash);
            indices_by_hash.entry(key_hash).or_default().push(idx);
        }

        let mut agg_hash: u64 = 0;
        for (&key_hash, value) in key_hashes.iter().zip(vals.iter()) {
            let mut hasher = create_hasher();
            value.hash(&mut hasher);
            let value_hash = hasher.finish();
            agg_hash ^= key_hash.wrapping_mul(MIX_KEY) ^ value_hash.wrapping_mul(MIX_VAL);
        }

        let m = keys.len();
        let cap = probe_capacity(m);
        let mut table = vec![
            Slot {
                hash: EMPTY,
                idx: 0
            };
            cap
        ]
        .into_boxed_slice();

        key_hashes.iter().enumerate().for_each(|(i, k_hash)| {
            table_insert(&mut table, *k_hash, i as u32);
        });

        Self {
            keys: keys.into_boxed_slice(),
            vals: vals.into_boxed_slice(),
            table,
            hash: agg_hash,
        }
    }

    /// Constructs a new [`FrozenMap`] from pairs with no duplicate checking.
    ///
    /// This is a faster O(n) construction path when the caller guarantees
    /// that there are no duplicate keys. Use this only when you can ensure
    /// the input contains unique keys, otherwise the resulting map may have
    /// incorrect behavior.
    ///
    /// # Arguments
    ///
    /// * `entries` - An iterator of `(key, value)` pairs (must have unique keys)
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] containing all key-value pairs without deduplication.
    ///
    /// # Safety
    ///
    /// The caller must guarantee that all keys are unique. If duplicate keys
    /// are present, the map will contain undefined behavior (multiple entries
    /// with the same key).
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - hashing and table construction without deduplication overhead
    /// - **Space**: O(n)
    pub fn new_no_dedup(entries: impl IntoIterator<Item = (K, V)>) -> Self {
        let pairs: Vec<(K, V)> = entries.into_iter().collect();

        if pairs.is_empty() {
            let cap = probe_capacity(0);
            return Self {
                keys: Box::new([]),
                vals: Box::new([]),
                table: vec![
                    Slot {
                        hash: EMPTY,
                        idx: 0
                    };
                    cap
                ]
                .into_boxed_slice(),
                hash: 0,
            };
        }

        let n = pairs.len();
        let mut keys: Vec<K> = Vec::with_capacity(n);
        let mut vals: Vec<V> = Vec::with_capacity(n);
        let mut agg_hash: u64 = 0;
        let mut key_hashes: Vec<u64> = Vec::with_capacity(n);

        for (k, v) in pairs {
            let mut kh = create_hasher();
            k.hash(&mut kh);
            let k_hash = kh.finish();

            let mut vh = create_hasher();
            v.hash(&mut vh);
            let v_hash = vh.finish();

            agg_hash ^= k_hash.wrapping_mul(MIX_KEY) ^ v_hash.wrapping_mul(MIX_VAL);
            keys.push(k);
            vals.push(v);
            key_hashes.push(k_hash);
        }

        let m = keys.len();
        let cap = probe_capacity(m);
        let mut table = vec![
            Slot {
                hash: EMPTY,
                idx: 0
            };
            cap
        ]
        .into_boxed_slice();

        key_hashes.iter().enumerate().for_each(|(i, k_hash)| {
            table_insert(&mut table, *k_hash, i as u32);
        });

        Self {
            keys: keys.into_boxed_slice(),
            vals: vals.into_boxed_slice(),
            table,
            hash: agg_hash,
        }
    }

    /// Constructs a new [`FrozenMap`] from deduplicated pairs with pre-computed key hashes.
    ///
    /// This is the fastest O(n) construction path when the caller provides pre-computed hashes
    /// and guarantees keys are already deduplicated. This is useful when integrating with
    /// external systems that have already computed hashes (e.g., Python's hash()).
    ///
    /// # Arguments
    ///
    /// * `keys` - Vector of unique keys
    /// * `vals` - Vector of values (same length as keys)
    /// * `key_hashes` - Pre-computed 64-bit hashes for each key
    /// * `agg_hash` - Pre-computed aggregate hash of all key-value pairs
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] built from the provided data.
    ///
    /// # Safety
    ///
    /// The caller must guarantee:
    /// - All keys are unique
    /// - `keys.len() == vals.len() == key_hashes.len()`
    /// - Each `key_hashes[i]` is the correct hash of `keys[i]`
    /// - `agg_hash` is the correct aggregate hash computed from all pairs
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - only table construction, no hashing or deduplication
    /// - **Space**: O(n)
    pub fn new_with_hashes(
        keys: Vec<K>,
        vals: Vec<V>,
        key_hashes: Vec<u64>,
        agg_hash: u64,
    ) -> Self {
        if keys.is_empty() {
            let cap = probe_capacity(0);
            return Self {
                keys: Box::new([]),
                vals: Box::new([]),
                table: vec![
                    Slot {
                        hash: EMPTY,
                        idx: 0
                    };
                    cap
                ]
                .into_boxed_slice(),
                hash: 0,
            };
        }

        let m = keys.len();
        let cap = probe_capacity(m);
        let mut table = vec![
            Slot {
                hash: EMPTY,
                idx: 0
            };
            cap
        ]
        .into_boxed_slice();

        key_hashes.iter().enumerate().for_each(|(i, k_hash)| {
            table_insert(&mut table, *k_hash, i as u32);
        });

        Self {
            keys: keys.into_boxed_slice(),
            vals: vals.into_boxed_slice(),
            table,
            hash: agg_hash,
        }
    }

    /// Constructs a [`FrozenMap`] by associating each key with the same value.
    ///
    /// This is equivalent to `FrozenMap::new(keys.into_iter().map(|k| (k, value.clone())))`.
    ///
    /// # Arguments
    ///
    /// * `keys` - An iterator of keys
    /// * `value` - The value to associate with each key
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] with each key mapped to the same value.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map = FrozenMap::fromkeys(["x", "y", "z"], 0_i32);
    /// assert_eq!(map["x"], 0);
    /// assert_eq!(map["y"], 0);
    /// assert_eq!(map["z"], 0);
    /// assert_eq!(map.len(), 3);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - construction from n key-value pairs
    /// - **Space**: O(n)
    pub fn fromkeys(keys: impl IntoIterator<Item = K>, value: V) -> Self
    where
        V: Clone,
    {
        Self::new(keys.into_iter().map(|k| (k, value.clone())))
    }

    /// Returns the number of entries in the map.
    ///
    /// # Returns
    ///
    /// The count of key-value pairs in the map.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1)]);
    /// assert_eq!(map.len(), 1);
    ///
    /// let empty: FrozenMap<&str, i32> = FrozenMap::new([]);
    /// assert_eq!(empty.len(), 0);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) - returns the length of the keys slice
    /// - **Space**: O(1)
    #[inline(always)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Returns `true` if the map contains no entries.
    ///
    /// # Returns
    ///
    /// `true` if the map has zero entries, `false` otherwise.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let empty: FrozenMap<&str, i32> = FrozenMap::new([]);
    /// assert!(empty.is_empty());
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1)]);
    /// assert!(!map.is_empty());
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    #[inline(always)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Returns the pre-computed aggregate hash of all entries.
    ///
    /// This is the raw hash value computed at construction time. It's useful when
    /// the caller needs the hash value without going through the [`Hash`] trait.
    ///
    /// # Returns
    ///
    /// The pre-computed 64-bit aggregate hash.
    ///
    /// # Note
    ///
    /// The aggregate hash is insertion-order-independent: maps with the same
    /// key-value pairs in different orders produce identical hashes.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    #[inline(always)]
    #[must_use]
    pub fn precomputed_hash(&self) -> u64 {
        self.hash
    }

    /// O(1) amortised lookup via the open-addressing probe table.
    ///
    /// Uses linear probing with power-of-two capacity and load factor ≤ 0.5,
    /// which guarantees ≤ 2 expected probes under uniform hash distribution.
    ///
    /// # Arguments
    ///
    /// * `key` - The key to look up
    ///
    /// # Returns
    ///
    /// The index into the parallel `keys`/`vals` slices if found, or `None` on a miss.
    ///
    /// # Algorithm
    ///
    /// ```text
    /// h = AHasher(key)
    /// slot = h % capacity
    /// loop:
    ///   if table[slot].hash == EMPTY: return None
    ///   if table[slot].hash == h && keys[table[slot].idx] == key: return Some(idx)
    ///   slot = (slot + 1) & (capacity - 1)
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortised; O(n) worst case under adversarial hash inputs
    /// - **Space**: O(1)
    #[inline(always)]
    pub(super) fn find_idx<Q>(&self, key: &Q) -> Option<usize>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let mut kh = create_hasher();
        key.hash(&mut kh);
        let key_hash = kh.finish();

        let cap = self.table.len();
        let mask = cap - 1;
        let mut slot = (key_hash as usize) & mask;

        loop {
            let s = self.table[slot];
            if s.hash == EMPTY {
                return None;
            }
            if s.hash == key_hash {
                let idx = s.idx as usize;
                if self.keys[idx].borrow() == key {
                    return Some(idx);
                }
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Returns a reference to the value for `key`, or `None`.
    ///
    /// # Arguments
    ///
    /// * `key` - The key to look up
    ///
    /// # Returns
    ///
    /// A reference to the value if the key exists, or `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1)]);
    /// assert_eq!(map.get("a"), Some(&1));
    /// assert_eq!(map.get("b"), None);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortised via [`find_idx`]
    /// - **Space**: O(1)
    #[inline(always)]
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.find_idx(key).map(|i| &self.vals[i])
    }

    /// Returns a reference to the value for `key` using a pre-computed hash and comparison function.
    ///
    /// This is useful when the hash is already known (e.g., from Python's `hash()`) to avoid
    /// recomputing it. The comparison function handles key equality after hash match.
    ///
    /// # Arguments
    ///
    /// * `key_hash` - The pre-computed 64-bit hash of the key
    /// * `eq_fn` - A function that returns `true` if a stored key equals the query key
    ///
    /// # Returns
    ///
    /// A reference to the value if found, or `None` otherwise.
    ///
    /// # Examples
    ///
    /// This method is primarily for internal use when you have pre-computed hashes.
    /// For normal lookups, use [`FrozenMap::get`] instead.
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1)]);
    /// let value = map.get(&"a");
    /// assert_eq!(value, Some(&1));
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortised (linear probing)
    /// - **Space**: O(1)
    #[inline(always)]
    pub fn get_by_hash<F>(&self, key_hash: u64, eq_fn: F) -> Option<&V>
    where
        F: Fn(&K) -> bool,
    {
        let cap = self.table.len();
        let mask = cap - 1;
        let mut slot = (key_hash as usize) & mask;

        loop {
            let s = self.table[slot];
            if s.hash == EMPTY {
                return None;
            }
            if s.hash == key_hash {
                let idx = s.idx as usize;
                if eq_fn(&self.keys[idx]) {
                    return Some(&self.vals[idx]);
                }
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Returns `(&K, &V)` for `key`, or `None`.
    ///
    /// # Arguments
    ///
    /// * `key` - The key to look up
    ///
    /// # Returns
    ///
    /// A tuple of references to the key and value if found, or `None` otherwise.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<String, i32> = FrozenMap::new([("a".to_string(), 1)]);
    /// let (k, v) = map.get_key_value("a").unwrap();
    /// assert_eq!(k, "a");
    /// assert_eq!(*v, 1);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortised via [`find_idx`]
    /// - **Space**: O(1)
    #[inline]
    pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.find_idx(key).map(|i| (&self.keys[i], &self.vals[i]))
    }

    /// Returns `true` if the map contains an entry for `key`.
    ///
    /// # Arguments
    ///
    /// * `key` - The key to check
    ///
    /// # Returns
    ///
    /// `true` if the key exists in the map, `false` otherwise.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1)]);
    /// assert!(map.contains_key("a"));
    /// assert!(!map.contains_key("z"));
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortised via [`find_idx`]
    /// - **Space**: O(1)
    #[inline]
    #[must_use]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.find_idx(key).is_some()
    }

    /// Returns an iterator over references to keys in insertion order.
    ///
    /// # Returns
    ///
    /// A slice iterator over the keys in their insertion order.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("b", 2), ("a", 1)]);
    /// let keys: Vec<_> = map.keys().collect();
    /// assert!(keys.contains(&&"a") && keys.contains(&&"b"));
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) to iterate all keys
    /// - **Space**: O(1) - the iterator borrows the keys slice
    #[inline(always)]
    pub fn keys(&self) -> slice::Iter<'_, K> {
        self.keys.iter()
    }

    /// Returns an iterator over references to each value.
    ///
    /// Values are returned in the same order as their corresponding keys (insertion order).
    ///
    /// # Returns
    ///
    /// A slice iterator over the values in insertion order.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("b", 2), ("a", 1)]);
    /// let vals: Vec<_> = map.values().collect();
    /// assert!(vals.contains(&&1) && vals.contains(&&2));
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) to iterate all values
    /// - **Space**: O(1) - the iterator borrows the values slice
    #[inline(always)]
    pub fn values(&self) -> slice::Iter<'_, V> {
        self.vals.iter()
    }

    /// Returns an iterator over `(&K, &V)` pairs in insertion order.
    ///
    /// # Returns
    ///
    /// A zipped iterator over key-value pairs in insertion order.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let map: FrozenMap<&str, i32> = FrozenMap::new([("a", 1)]);
    /// let items: Vec<_> = map.items().collect();
    /// assert_eq!(items, vec![(&"a", &1)]);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) to iterate all items
    /// - **Space**: O(1) - the iterator borrows the keys and values slices
    #[inline(always)]
    pub fn items(&self) -> core::iter::Zip<slice::Iter<'_, K>, slice::Iter<'_, V>> {
        self.keys.iter().zip(self.vals.iter())
    }

    /// Returns the merge of `self` and `other` (other wins on key collision).
    ///
    /// When both maps contain the same key, the value from `other` takes precedence
    /// (last-write-wins). Neither original map is modified.
    ///
    /// # Arguments
    ///
    /// * `other` - The map to merge with
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] containing all key-value pairs from both maps.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let a: FrozenMap<&str, i32> = FrozenMap::new([("a", 1), ("b", 2)]);
    /// let b: FrozenMap<&str, i32> = FrozenMap::new([("b", 99), ("c", 3)]);
    /// let merged = a.merge(&b);
    /// assert_eq!(merged["a"], 1);
    /// assert_eq!(merged["b"], 99);  // other wins
    /// assert_eq!(merged["c"], 3);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n + m) - collects all pairs and rebuilds the map
    /// - **Space**: O(n + m) - allocation for the new map
    #[must_use]
    pub fn merge(&self, other: &Self) -> Self
    where
        K: Clone,
        V: Clone,
    {
        let mut pairs: Vec<(K, V)> = Vec::with_capacity(self.len() + other.len());
        pairs.extend(self.items().map(|(k, v)| (k.clone(), v.clone())));
        pairs.extend(other.items().map(|(k, v)| (k.clone(), v.clone())));
        Self::new(pairs)
    }

    /// Returns a new map with `key` mapped to `value`.
    ///
    /// If the key already exists, its value is replaced (last-write-wins).
    /// The original map is not modified.
    ///
    /// # Arguments
    ///
    /// * `key` - The key to add or update
    /// * `value` - The value to associate with the key
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] with the key-value pair added or updated.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let a: FrozenMap<&str, i32> = FrozenMap::new([("a", 1)]);
    /// let b = a.with("b", 2);
    /// assert_eq!(b["a"], 1);
    /// assert_eq!(b["b"], 2);
    /// assert_eq!(a.len(), 1);  // original unchanged
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - collects all pairs and rebuilds the map
    /// - **Space**: O(n) - allocation for the new map
    #[must_use]
    pub fn with(&self, key: K, value: V) -> Self
    where
        K: Clone,
        V: Clone,
    {
        let mut pairs: Vec<(K, V)> = Vec::with_capacity(self.len() + 1);
        pairs.extend(self.items().map(|(k, v)| (k.clone(), v.clone())));
        pairs.push((key, value));
        Self::new(pairs)
    }

    /// Returns a new map with `key` removed.
    ///
    /// If the key does not exist, the map is returned unchanged (but as a new instance).
    /// The original map is not modified.
    ///
    /// # Arguments
    ///
    /// * `key` - The key to remove
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] without the specified key.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let a: FrozenMap<&str, i32> = FrozenMap::new([("a", 1), ("b", 2)]);
    /// let b = a.without("a");
    /// assert!(!b.contains_key("a"));
    /// assert_eq!(b["b"], 2);
    /// assert_eq!(a.len(), 2);  // original unchanged
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - filters all pairs and rebuilds the map
    /// - **Space**: O(n) - allocation for the new map
    #[must_use]
    pub fn without<Q>(&self, key: &Q) -> Self
    where
        K: Borrow<Q> + Clone + Hash + Ord,
        Q: Hash + Eq + Ord + ?Sized,
        V: Clone,
    {
        let pairs: Vec<(K, V)> = self
            .items()
            .filter(|(k, _)| <K as Borrow<Q>>::borrow(k) != key)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Self::new(pairs)
    }

    /// Returns a new map containing only keys present in **both** maps (self's values win).
    ///
    /// When both maps contain the same key, the value from `self` is retained.
    /// Neither original map is modified.
    ///
    /// # Arguments
    ///
    /// * `other` - The map to intersect with
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] containing only key-value pairs whose keys exist in both maps.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let a: FrozenMap<&str, i32> = FrozenMap::new([("a", 1), ("b", 2)]);
    /// let b: FrozenMap<&str, i32> = FrozenMap::new([("b", 99), ("c", 3)]);
    /// let inter = a.intersection(&b);
    /// assert_eq!(inter.len(), 1);
    /// assert_eq!(inter["b"], 2);  // self's value wins
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n log m) - each key in self requires a lookup in other
    /// - **Space**: O(min(n, m)) - at most the smaller map's size
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Self
    where
        K: Clone,
        V: Clone,
    {
        let pairs: Vec<(K, V)> = self
            .items()
            .filter(|(k, _)| other.contains_key(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Self::new(pairs)
    }

    /// Returns a new map with keys from either map (self priority on collision).
    ///
    /// When both maps contain the same key, the value from `self` is retained.
    /// Neither original map is modified.
    ///
    /// # Arguments
    ///
    /// * `other` - The map to union with
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] containing all key-value pairs from both maps.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let a: FrozenMap<&str, i32> = FrozenMap::new([("a", 1), ("b", 2)]);
    /// let b: FrozenMap<&str, i32> = FrozenMap::new([("b", 99), ("c", 3)]);
    /// let u = a.union(&b);
    /// assert_eq!(u["b"], 2);  // self's value wins
    /// assert_eq!(u["c"], 3);
    /// assert_eq!(u.len(), 3);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O((n + m) log(n + m)) - collects all pairs and rebuilds the map
    /// - **Space**: O(n + m) - allocation for the new map
    #[must_use]
    pub fn union(&self, other: &Self) -> Self
    where
        K: Clone,
        V: Clone,
    {
        let mut pairs: Vec<(K, V)> = Vec::with_capacity(self.len() + other.len());
        pairs.extend(other.items().map(|(k, v)| (k.clone(), v.clone())));
        pairs.extend(self.items().map(|(k, v)| (k.clone(), v.clone())));
        Self::new(pairs)
    }

    /// Returns a new map with all keys from `other` removed.
    ///
    /// Returns only key-value pairs from `self` whose keys are not present in `other`.
    /// Neither original map is modified.
    ///
    /// # Arguments
    ///
    /// * `other` - The map whose keys should be removed
    ///
    /// # Returns
    ///
    /// A new [`FrozenMap`] containing only key-value pairs whose keys are not in `other`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use frozendict::frozen_map::FrozenMap;
    ///
    /// let a: FrozenMap<&str, i32> = FrozenMap::new([("a", 1), ("b", 2), ("c", 3)]);
    /// let b: FrozenMap<&str, i32> = FrozenMap::new([("b", 0), ("c", 0)]);
    /// let diff = a.difference(&b);
    /// assert_eq!(diff.len(), 1);
    /// assert_eq!(diff["a"], 1);
    /// ```
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n log m) - each key in self requires a lookup in other
    /// - **Space**: O(n) - at most the size of self
    #[must_use]
    pub fn difference(&self, other: &Self) -> Self
    where
        K: Clone,
        V: Clone,
    {
        let pairs: Vec<(K, V)> = self
            .items()
            .filter(|(k, _)| !other.contains_key(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Self::new(pairs)
    }
}
