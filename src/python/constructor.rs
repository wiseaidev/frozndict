// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Construction helpers for FrozenDict.
//!
//! Provides functions to construct `PyMap` instances from various Python sources:
//! - [`from_dict`] - From a CPython `PyDict`
//! - [`from_pairs`] - From an iterator of `(key, value)` pairs

use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::Arc;

use super::storage::PyMap;
use super::types::Obj;

/// Constructs a `PyMap` from a CPython dictionary.
///
/// Copies the source dictionary to ensure immutability and wraps it in an `Arc`
/// for shared ownership across multiple `FrozenDict` wrappers.
///
/// # Arguments
///
/// * `py` - Python GIL token
/// * `d` - The source CPython dictionary
///
/// # Returns
///
/// An `Arc`-wrapped `PyMap` containing a copy of the source dictionary.
#[inline(always)]
pub fn from_dict(py: Python, d: Py<PyDict>) -> PyResult<Arc<PyMap>> {
    Ok(Arc::new(PyMap::from_dict(py, d.bind(py))?))
}

/// Constructs a `PyMap` from an iterator of key-value pairs.
///
/// Delegates to CPython's `PyDict` for handling deduplication and hash computation.
/// The result is wrapped in an `Arc` for shared ownership.
///
/// # Arguments
///
/// * `py` - Python GIL token
/// * `pairs` - Vector of `(key, value)` pairs
/// * `may_have_dups` - Whether duplicates may exist (currently unused, kept for API compatibility)
///
/// # Returns
///
/// An `Arc`-wrapped `PyMap` containing all key-value pairs.
#[inline(always)]
pub fn from_pairs(py: Python, pairs: Vec<(Obj, Obj)>, may_have_dups: bool) -> PyResult<Arc<PyMap>> {
    let n = pairs.len();

    Ok(Arc::new(PyMap::from_pairs(py, pairs, n, may_have_dups)?))
}

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
