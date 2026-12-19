// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! # FrozenMap: State-of-the-art immutable key-value store
//!
//! [`FrozenMap<K, V>`] is a fully immutable, hashable dictionary implementation designed
//! for high-performance scenarios where construction is infrequent but lookup and iteration
//! are hot paths. It backs both the Python (`FrozenDict`) and Node.js bindings.
//!
//! ## Design Goals (in priority order)
//!
//! 1. **O(1) amortised lookup**: open-addressing probe table at load factor ≤ 0.5 ensures
//!    expected probe length ≤ 2 slots.
//! 2. **O(n) sequential iteration**: Structure-of-Arrays (SoA) layout with separate `Box<[K]>`
//!    and `Box<[V]>` slices provides perfect cache-line prefetch with zero pointer-chasing.
//! 3. **O(1) hash/equality short-circuit**: aggregate hash pre-computed at construction enables
//!    instant rejection of unequal maps without element-wise comparison.
//! 4. **`no_std` + `forbid(unsafe_code)`**: usable in bare-metal, WASM, and embedded contexts.
//!
//! ## Memory Layout
//!
//! The data structure uses a Structure-of-Arrays (SoA) layout for optimal cache locality:
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────┐
//! │ FrozenMap<K, V>                                         │
//! ├─────────────────────────────────────────────────────────┤
//! │ keys:  Box<[K]>      ← insertion-ordered; sequential iteration │
//! │ vals:  Box<[V]>      ← parallel to keys; same index maps to value  │
//! │ table: Box<[Slot]>   ← open-addressing probe table; power-of-two │
//! │ hash:  u64           ← pre-computed aggregate for O(1) equals/hash │
//! └─────────────────────────────────────────────────────────┘
//! ```
//!
//! Keys and values are stored in separate parallel arrays (SoA) rather than an array
//! of `(K, V)` tuples. This eliminates pointer indirection during iteration and enables
//! SIMD-friendly memory access patterns.
//!
//! ## Probe Table
//!
//! A compact linear-probe table maps `key_hash → index into keys[]`:
//!
//! - Each slot is a `(u64, u32)` pair (`hash` + `idx`) packed with `#[repr(C)]` (12 bytes on 64-bit)
//! - Capacity is always the next power-of-two ≥ `2n` (load factor ≤ 0.5)
//! - Empty slots carry `hash = EMPTY = u64::MAX`
//! - Linear probing with wraparound: `slot = (slot + 1) & (cap - 1)`
//!
//! Lookup algorithm:
//! ```text
//! h = key.hash()
//! slot = h % capacity
//! loop:
//!   if table[slot].hash == EMPTY: not found
//!   if table[slot].hash == h && keys[table[slot].idx] == key: found
//!   slot = (slot + 1) & (capacity - 1)
//! ```
//!
//! The 0.5 load factor bounds the expected probe length to ≤ 2 slots under uniform hash
//! distribution, providing O(1) amortised lookup.
//!
//! ## Hash Mixing
//!
//! The aggregate hash is computed during construction using multiplicative mixing constants
//! derived from the golden ratio approximation `φ × 2⁶⁴`:
//!
//! ```text
//! agg_hash ^= (k_hash × MIX_KEY) ^ (v_hash × MIX_VAL)
//! ```
//!
//! This XOR-based combination ensures insertion-order independence: maps with the same
//! key-value pairs in different orders produce identical aggregate hashes.
//!
//! ## Module Structure
//!
//! | Sub-module | Contents |
//! |---|---|
//! | [`slot`]  | [`slot::Slot`], constants (`MIX_KEY`, `MIX_VAL`, `EMPTY`), `probe_capacity`, `table_insert` |
//! | [`map`]   | [`FrozenMap`] struct, construction (`new`, `fromkeys`), lookup (`find_idx`, `get`), functional updates (`merge`, `with`, `without`, `intersection`, `union`, `difference`) |
//! | [`iter`]  | `IntoIterator` (consuming and borrowing), `FromIterator` |
//! | [`fmt`]   | `fmt::Debug`, `fmt::Display`, [`FrozenMap::pretty_repr`] helper |
//! | [`ops`]   | Trait implementations: `Default`, `Hash`, `PartialEq`, `Eq`, `Index` |
//!
//! ## no_std Support
//!
//! The module uses only `alloc::{boxed::Box, vec::Vec}` with no `std` dependency, making it
//! suitable for `no_std` environments, WebAssembly, and embedded systems.
//!
//! ## See Also
//!
//! - [Open addressing - Wikipedia](https://en.wikipedia.org/wiki/Open_addressing) - Linear probing theory and performance analysis
//! - [Hash table - Wikipedia](https://en.wikipedia.org/wiki/Hash_table) - General hash table fundamentals
//! - [AHasher documentation](https://docs.rs/ahash) - Non-cryptographic hasher used for fast key hashing
//! - [Structure of Arrays - Wikipedia](https://en.wikipedia.org/wiki/AoS_and_SoA) - Cache-friendly data layout pattern

extern crate alloc;

pub mod slot;

mod fmt;
mod iter;
mod map;
mod ops;

pub use map::FrozenMap;
