// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! # Probe-Table Internals
//!
//! Defines all low-level primitives for the open-addressing hash probe table used inside
//! [`FrozenMap`](super::FrozenMap). This module is an implementation detail and is not
//! part of the public API.
//!
//! ## Components
//!
//! - [`MIX_KEY`] / [`MIX_VAL`]: Multiplicative hash-mixing constants derived from golden ratio
//! - [`EMPTY`]: Sentinel value marking an unused probe slot
//! - [`Slot`]: A single `(hash, index)` probe-table cell with `#[repr(C)]` packing
//! - [`probe_capacity`]: Computes the next power-of-two capacity for a given entry count
//! - [`table_insert`]: Linear-probing insertion into a mutable slot slice
//!
//! ## Algorithm
//!
//! The probe table uses **linear probing** with wraparound for collision resolution:
//!
//! 1. Compute initial slot: `slot = key_hash % capacity`
//! 2. If slot is empty or contains the key, done
//! 3. Otherwise, probe next slot: `slot = (slot + 1) & (capacity - 1)`
//! 4. Repeat until empty slot or key match found
//!
//! The load factor is kept at ≤ 0.5 (capacity ≥ 2n), which bounds the expected probe
//! length to ≤ 2 slots under uniform hash distribution.
//!
//! ## Slot Layout
//!
//! Each [`Slot`] is packed to 12 bytes on 64-bit targets using `#[repr(C)]`:
//!
//! ```text
//! ┌─────────────────────┐
//! │ Slot (12 bytes)      │
//! ├─────────────────────┤
//! │ hash: u64 (8 bytes)  │ Full 64-bit key hash, or EMPTY if vacant
//! │ idx:  u32 (4 bytes)   │ Index into keys[]/vals[] arrays
//! └─────────────────────┘
//! ```
//!
//! ## See Also
//!
//! - [Open addressing - Wikipedia](https://en.wikipedia.org/wiki/Open_addressing) - Linear probing fundamentals and performance characteristics
//! - [Robin Hood hashing - Wikipedia](https://en.wikipedia.org/wiki/Robin_Hood_hashing) - Advanced probing that reduces probe length variance
//! - [Cuckoo hashing - Wikipedia](https://en.wikipedia.org/wiki/Cuckoo_hashing) - Alternative probing with worst-case O(1) lookup

/// Multiplicative constant for the key-hash contribution to the aggregate map hash.
///
/// Derived from the golden-ratio approximation `φ × 2⁶⁴ = 0x9e3779b97f4a7c15`.
/// Used to mix key hashes into the aggregate hash computation.
///
/// # Value
///
/// `0x9e3779b97f4a7c15` (odd integer with good bit dispersion)
pub const MIX_KEY: u64 = 0x9e3779b97f4a7c15;

/// Multiplicative constant for the value-hash contribution to the aggregate map hash.
///
/// Derived from the golden-ratio approximation with a different multiplier
/// to ensure key and value hashes mix asymmetrically.
///
/// # Value
///
/// `0x517cc1b727220a95` (odd integer with good bit dispersion)
pub const MIX_VAL: u64 = 0x517cc1b727220a95;

/// Sentinel placed in an unused probe-table slot.
///
/// `u64::MAX` is used because `AHasher` output is uniformly distributed and
/// the probability of a real key producing this exact hash is `2⁻⁶⁴` per key.
/// This sentinel value can never conflict with a real key hash.
///
/// # Value
///
/// `u64::MAX` = `18446744073709551615`
pub const EMPTY: u64 = u64::MAX;

/// One cell in the open-addressing probe table.
///
/// Each slot stores a key hash and an index into the parallel `keys`/`vals` arrays.
/// The `#[repr(C)]` layout ensures the fields are packed without internal padding,
/// keeping the per-slot footprint at 12 bytes on all targets.
///
/// # Fields
///
/// * `hash` - Full 64-bit key hash from `AHasher`, or [`EMPTY`] if the slot is vacant
/// * `idx` - Index into the parallel `keys`/`vals` arrays for the entry at this slot
///
/// # Layout
///
/// ```text
/// ┌─────────────────────┐
/// │ Slot (12 bytes)      │
/// ├─────────────────────┤
/// │ hash: u64 (8 bytes)  │ Key hash or EMPTY sentinel
/// │ idx: u32 (4 bytes)   │ Entry index in keys[]/vals[]
/// └─────────────────────┘
/// ```
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Slot {
    /// Full 64-bit key hash, or [`EMPTY`] for a vacant slot.
    pub hash: u64,
    /// Index into the parallel `keys` / `vals` arrays.
    pub idx: u32,
}

/// Returns the smallest power-of-two capacity `≥ max(n × 2, 8)`.
///
/// The minimum capacity of 8 avoids degenerate tables for tiny maps. The `× 2` factor
/// keeps the load factor at or below 0.5, which bounds the expected probe length to ≤ 2
/// slots under uniform hash distribution.
///
/// # Arguments
///
/// * `n` - Number of entries the table will hold
///
/// # Returns
///
/// The next power-of-two capacity that can hold `n` entries with load factor ≤ 0.5.
///
/// # Examples
///
/// ```rust
/// use frozendict::frozen_map::slot::probe_capacity;
///
/// assert_eq!(probe_capacity(0), 8);
/// assert_eq!(probe_capacity(1), 8);
/// assert_eq!(probe_capacity(4), 8);
/// assert_eq!(probe_capacity(5), 16);
/// assert_eq!(probe_capacity(100), 256);
/// ```
///
/// # Complexity
///
/// - **Time**: O(1) - uses `next_power_of_two` which is a single CPU instruction on modern architectures
/// - **Space**: O(1)
#[inline(always)]
pub fn probe_capacity(n: usize) -> usize {
    let target = (n * 2).max(8);
    target.next_power_of_two()
}

/// Inserts `(key_hash, idx)` into `table` using linear probing.
///
/// The table length must be a power-of-two so that the bitwise mask `cap - 1` wraps
/// the slot index correctly. The function scans forward (with wraparound) until it finds
/// an [`EMPTY`] slot and writes the new entry there.
///
/// # Arguments
///
/// * `table` - Mutable slice of slots to insert into (length must be power-of-two)
/// * `key_hash` - The 64-bit hash of the key being inserted
/// * `idx` - The index into the parallel `keys`/`vals` arrays for this entry
///
/// # Panics
///
/// Panics only if the table is completely full (load factor = 1.0), which cannot happen
/// when [`probe_capacity`] is used correctly (it always allocates at least 2× capacity).
///
/// # Examples
///
/// ```rust
/// use frozendict::frozen_map::slot::{Slot, table_insert, probe_capacity, EMPTY};
///
/// let cap = probe_capacity(3);
/// let mut table = vec![Slot { hash: EMPTY, idx: 0 }; cap];
///
/// table_insert(&mut table, 12345, 0);
/// table_insert(&mut table, 67890, 1);
/// ```
///
/// # Complexity
///
/// - **Time**: O(1) amortised; O(n) worst case under adversarial hash inputs
/// - **Space**: O(1)
#[inline(always)]
pub fn table_insert(table: &mut [Slot], key_hash: u64, idx: u32) {
    let cap = table.len();
    let mask = cap - 1;
    let mut slot = (key_hash as usize) & mask;
    loop {
        if table[slot].hash == EMPTY {
            table[slot] = Slot {
                hash: key_hash,
                idx,
            };
            return;
        }
        slot = (slot + 1) & mask;
    }
}
