// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Type conversion helpers for FrozenDict construction.
//!
//! Provides functions to extract key-value pairs from various Python sources:
//! - [`freeze_value`] - Converts a Python value to an unbound object
//! - [`extract_pairs`] - Extracts pairs from dicts, FrozenDicts, mappings, or iterables

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use super::types::Obj;

/// Converts a Python value to an unbound object.
///
/// For immutable types, this is essentially a no-op. For mutable types,
/// the value should be deep-copied before being stored in a frozendict.
///
/// # Arguments
///
/// * `val` - The Python value to convert
///
/// # Returns
///
/// The value as an unbound `Py<PyAny>` object.
#[inline(always)]
pub fn freeze_value(val: Bound<PyAny>) -> PyResult<Obj> {
    Ok(val.unbind())
}

/// Extracts key-value pairs from a Python source.
///
/// Supports multiple source types:
/// - CPython `dict`: Extracts all items directly
/// - `FrozenDict`: Extracts pairs from the underlying storage
/// - Mapping protocol: Uses `keys()` method and lookups
/// - Iterable of 2-tuples: Iterates and extracts pairs
///
/// # Arguments
///
/// * `source` - The Python object to extract pairs from
///
/// # Returns
///
/// A tuple of `(pairs, may_have_dups)` where:
/// - `pairs` is a vector of `(key, value)` pairs
/// - `may_have_dups` is `true` if duplicates might exist in the source
///
/// # Errors
///
/// Returns `PyTypeError` if the iterable contains non-2-tuple items.
pub fn extract_pairs(source: &Bound<PyAny>) -> PyResult<(Vec<(Obj, Obj)>, bool)> {
    let py = source.py();

    if let Ok(d) = source.extract::<Py<PyDict>>() {
        let d = d.bind(py);
        let pairs = d.iter().map(|(k, v)| (k.unbind(), v.unbind())).collect();
        return Ok((pairs, false));
    }

    if let Ok(fd) = source.extract::<PyRef<super::dict::FrozenDict>>() {
        return Ok((fd.inner.pairs(py), false));
    }

    if source.hasattr("keys")? {
        let keys = source.call_method0("keys")?;
        let mut pairs = Vec::new();
        for k in keys.try_iter()? {
            let k = k?;
            let v = source.get_item(&k)?;
            pairs.push((k.unbind(), freeze_value(v)?));
        }
        return Ok((pairs, true));
    }

    let mut pairs: Vec<(Obj, Obj)> = Vec::new();
    for item in source.try_iter()? {
        let item = item?;
        let tup = item.extract::<Py<PyTuple>>()?.into_bound(py);
        if tup.len() != 2 {
            return Err(PyTypeError::new_err(
                "frozendict: each iterable item must be a 2-tuple",
            ));
        }
        let k = tup.get_item(0)?;
        let v = tup.get_item(1)?;
        pairs.push((k.unbind(), freeze_value(v)?));
    }
    Ok((pairs, true))
}

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
