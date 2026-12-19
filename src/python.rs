// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Python bindings for frozndict.
//!
//! Exposes the `FrozenDict` immutable hashable dictionary to Python via PyO3.
//! The implementation delegates to CPython's internal dictionary for operations,
//! ensuring full Python semantic compatibility while providing Rust-level caching
//! for performance-critical paths.
//!
//! ## Architecture
//!
//! - [`storage::PyMap`] - Core storage backend wrapping a CPython `PyDict` with lazy hash/iteration caches
//! - [`dict::FrozenDict`] - PyO3 class exposing the frozen dictionary interface
//! - [`views`] - Read-only view classes (`FrozenKeysView`, `FrozenValuesView`, `FrozenItemsView`)
//! - [`constructor`] - Construction helpers (`from_dict`, `from_pairs`)
//! - [`conversion`] - Type conversion helpers
//! - [`pyhash_key`] - Python hash/comparison helpers
//!
//! ## Performance Optimizations
//!
//! - **Lazy hash caching**: Python hash computed once and cached atomically
//! - **Tuple iteration cache**: `OnceLock`-cached tuples for repeated iteration
//! - **CPython delegation**: All operations delegate to CPython dict for correctness
//! - **String lookup cache**: One-entry cache for repeated exact string lookups
//!
//! ## See Also
//!
//! - [PyO3 documentation](https://pyo3.rs) - Python bindings for Rust
//! - [Python frozendict PEP](https://peps.python.org/pep-0416/) - Python frozendict specification

mod constructor;
mod conversion;
mod dict;
mod error;
mod pyhash_key;
mod storage;
mod types;
mod views;

pub use dict::FrozenDict;
pub use views::{FrozenItemsView, FrozenKeysView, FrozenValuesView};

use pyo3::prelude::*;

pub fn register_python_module(_py: Python, m: &Bound<PyModule>) -> PyResult<()> {
    m.add_class::<FrozenDict>()?;
    m.add_class::<FrozenKeysView>()?;
    m.add_class::<FrozenValuesView>()?;
    m.add_class::<FrozenItemsView>()?;
    Ok(())
}

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
