// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Read-only view classes for FrozenDict.
//!
//! Provides PyO3 classes that implement the Python view protocol:
//! - [`FrozenKeysView`] - Read-only view over dictionary keys
//! - [`FrozenValuesView`] - Read-only view over dictionary values
//! - [`FrozenItemsView`] - Read-only view over dictionary (key, value) pairs
//!
//! All views share the underlying `PyMap` via `Arc`, so caches are shared
//! across all views of the same dictionary.
//!
//! ## Set Operations
//!
//! All views support the set operations defined in Python's `collections.abc.Set`:
//! - `isdisjoint` - Check if views have no common elements
//! - `&` (intersection) - Common elements
//! - `|` (union) - All elements from both
//! - `-` (difference) - Elements in self but not other
//! - `^` (symmetric difference) - Elements in exactly one

use pyo3::prelude::*;
use pyo3::types::{PyFrozenSet, PyIterator, PyTuple};
use std::sync::Arc;

use super::storage::PyMap;
use super::types::Obj;

/// Read-only view over dictionary keys.
///
/// Implements the Python keys view protocol including set operations.
/// Shares the underlying `PyMap` via `Arc` for cache sharing.
#[pyclass(name = "FrozenKeysView", frozen)]
pub struct FrozenKeysView {
    inner: Arc<PyMap>,
}

impl FrozenKeysView {
    /// Creates a new keys view.
    ///
    /// # Arguments
    ///
    /// * `inner` - The shared `PyMap` to view
    #[inline]
    pub fn new(inner: Arc<PyMap>) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl FrozenKeysView {
    /// Returns the number of keys.
    #[inline]
    fn __len__(&self) -> usize {
        self.inner.len()
    }

    /// Checks if a key is in the view.
    fn __contains__(&self, py: Python, key: &Bound<PyAny>) -> PyResult<bool> {
        Ok(self.inner.get_item(py, key)?.is_some())
    }

    /// Returns an iterator over keys.
    fn __iter__(&self, py: Python) -> PyResult<Py<PyIterator>> {
        self.inner.iter_keys(py)
    }

    /// Returns the string representation.
    fn __repr__(&self, py: Python) -> PyResult<String> {
        let n = self.inner.len();
        let estimated_capacity = 18 + n * 8;
        let mut out = String::with_capacity(estimated_capacity);
        out.push_str("frozendict_keys([");
        let mut first = true;
        for (key, _) in self.inner.pairs(py) {
            if !first {
                out.push_str(", ");
            }
            first = false;
            out.push_str(&key.bind(py).repr()?.to_string());
        }
        out.push_str("])");
        Ok(out)
    }

    /// Returns `True` if the view has no elements in common with other.
    fn isdisjoint(&self, py: Python, other: &Bound<PyAny>) -> PyResult<bool> {
        for item in other.try_iter()? {
            let item = item?;
            if self.__contains__(py, &item)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Returns the intersection as a frozenset.
    fn __and__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Py<PyFrozenSet>> {
        let result: Vec<Obj> = self
            .inner
            .pairs(py)
            .into_iter()
            .filter_map(|(key, _)| {
                other
                    .contains(key.bind(py))
                    .ok()
                    .and_then(|c| c.then_some(key))
            })
            .collect();
        PyFrozenSet::new(py, result.iter().map(|o| o.bind(py))).map(|b| b.unbind())
    }

    /// Returns the union as a frozenset.
    fn __or__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Py<PyFrozenSet>> {
        let mut items: Vec<Obj> = self
            .inner
            .pairs(py)
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        for item in other.try_iter()? {
            items.push(item?.unbind());
        }
        PyFrozenSet::new(py, items.iter().map(|o| o.bind(py))).map(|b| b.unbind())
    }

    /// Returns the difference as a frozenset.
    fn __sub__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Py<PyFrozenSet>> {
        let result: Vec<Obj> = self
            .inner
            .pairs(py)
            .into_iter()
            .filter_map(|(key, _)| {
                other
                    .contains(key.bind(py))
                    .ok()
                    .and_then(|c| (!c).then_some(key))
            })
            .collect();
        PyFrozenSet::new(py, result.iter().map(|o| o.bind(py))).map(|b| b.unbind())
    }

    /// Returns the symmetric difference as a frozenset.
    fn __xor__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Py<PyFrozenSet>> {
        let self_set = self.__sub__(py, other)?;
        let mut result: Vec<Obj> = self_set.bind(py).iter().map(|o| o.unbind()).collect();
        for item in other.try_iter()? {
            let item = item?;
            if !self.__contains__(py, &item)? {
                result.push(item.unbind());
            }
        }
        PyFrozenSet::new(py, result.iter().map(|o| o.bind(py))).map(|b| b.unbind())
    }
}

/// Read-only view over dictionary values.
///
/// Implements the Python values view protocol. Does not support set operations
/// since values are not guaranteed to be hashable or unique.
#[pyclass(name = "FrozenValuesView", frozen)]
pub struct FrozenValuesView {
    inner: Arc<PyMap>,
}

impl FrozenValuesView {
    /// Creates a new values view.
    ///
    /// # Arguments
    ///
    /// * `inner` - The shared `PyMap` to view
    #[inline]
    pub fn new(inner: Arc<PyMap>) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl FrozenValuesView {
    /// Returns the number of values.
    #[inline]
    fn __len__(&self) -> usize {
        self.inner.len()
    }

    /// Returns an iterator over values.
    fn __iter__(&self, py: Python) -> PyResult<Py<PyIterator>> {
        self.inner.iter_values(py)
    }

    /// Returns the string representation.
    fn __repr__(&self, py: Python) -> PyResult<String> {
        let n = self.inner.len();
        let estimated_capacity = 20 + n * 8;
        let mut out = String::with_capacity(estimated_capacity);
        out.push_str("frozendict_values([");
        let mut first = true;
        for (_, value) in self.inner.pairs(py) {
            if !first {
                out.push_str(", ");
            }
            first = false;
            out.push_str(&value.bind(py).repr()?.to_string());
        }
        out.push_str("])");
        Ok(out)
    }
}

/// Read-only view over dictionary (key, value) pairs.
///
/// Implements the Python items view protocol including set operations.
/// Shares the underlying `PyMap` via `Arc` for cache sharing.
#[pyclass(name = "FrozenItemsView", frozen)]
pub struct FrozenItemsView {
    inner: Arc<PyMap>,
}

impl FrozenItemsView {
    /// Creates a new items view.
    ///
    /// # Arguments
    ///
    /// * `inner` - The shared `PyMap` to view
    #[inline]
    pub fn new(inner: Arc<PyMap>) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl FrozenItemsView {
    /// Returns the number of items.
    #[inline]
    fn __len__(&self) -> usize {
        self.inner.len()
    }

    /// Checks if an item (key, value tuple) is in the view.
    fn __contains__(&self, py: Python, item: &Bound<PyAny>) -> PyResult<bool> {
        let Ok(tuple) = item.extract::<Py<PyTuple>>() else {
            return Ok(false);
        };

        let tuple = tuple.bind(py);

        if tuple.len() != 2 {
            return Ok(false);
        }

        let key = tuple.get_item(0)?;
        let value = tuple.get_item(1)?;

        let Some(stored_value) = self.inner.get_item(py, &key)? else {
            return Ok(false);
        };

        stored_value.eq(&value)
    }

    /// Returns an iterator over (key, value) pairs.
    fn __iter__(&self, py: Python) -> PyResult<Py<PyIterator>> {
        self.inner.iter_items(py)
    }

    /// Returns the string representation.
    fn __repr__(&self, py: Python) -> PyResult<String> {
        let n = self.inner.len();
        let estimated_capacity = 20 + n * 16;
        let mut out = String::with_capacity(estimated_capacity);
        out.push_str("frozendict_items([");
        let mut first = true;
        for (key, value) in self.inner.pairs(py) {
            if !first {
                out.push_str(", ");
            }
            first = false;
            out.push('(');
            out.push_str(&key.bind(py).repr()?.to_string());
            out.push_str(", ");
            out.push_str(&value.bind(py).repr()?.to_string());
            out.push(')');
        }
        out.push_str("])");
        Ok(out)
    }

    /// Returns `True` if the view has no elements in common with other.
    fn isdisjoint(&self, py: Python, other: &Bound<PyAny>) -> PyResult<bool> {
        for item in other.try_iter()? {
            let item = item?;
            if self.__contains__(py, &item)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Returns the intersection as a frozenset.
    fn __and__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Py<PyFrozenSet>> {
        let result: Vec<Obj> = self
            .inner
            .pairs(py)
            .into_iter()
            .filter_map(|(key, value)| {
                let tup = PyTuple::new(py, [key.bind(py), value.bind(py)]).ok()?;
                other
                    .contains(tup.as_any())
                    .ok()
                    .and_then(|c| c.then(|| tup.into_any().unbind()))
            })
            .collect();
        PyFrozenSet::new(py, result.iter().map(|o| o.bind(py))).map(|b| b.unbind())
    }

    /// Returns the union as a frozenset.
    fn __or__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Py<PyFrozenSet>> {
        let mut items: Vec<Obj> = self
            .inner
            .pairs(py)
            .into_iter()
            .map(|(key, value)| {
                PyTuple::new(py, [key.bind(py), value.bind(py)]).map(|t| t.into_any().unbind())
            })
            .collect::<PyResult<_>>()?;
        for item in other.try_iter()? {
            items.push(item?.unbind());
        }
        PyFrozenSet::new(py, items.iter().map(|o| o.bind(py))).map(|b| b.unbind())
    }

    /// Returns the difference as a frozenset.
    fn __sub__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Py<PyFrozenSet>> {
        let result: Vec<Obj> = self
            .inner
            .pairs(py)
            .into_iter()
            .filter_map(|(key, value)| {
                let tup = PyTuple::new(py, [key.bind(py), value.bind(py)]).ok()?;
                other
                    .contains(tup.as_any())
                    .ok()
                    .and_then(|c| (!c).then(|| tup.into_any().unbind()))
            })
            .collect();
        PyFrozenSet::new(py, result.iter().map(|o| o.bind(py))).map(|b| b.unbind())
    }

    /// Returns the symmetric difference as a frozenset.
    fn __xor__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Py<PyFrozenSet>> {
        let self_set = self.__sub__(py, other)?;
        let mut result: Vec<Obj> = self_set.bind(py).iter().map(|o| o.unbind()).collect();
        for item in other.try_iter()? {
            let item = item?;
            if !self.__contains__(py, &item)? {
                result.push(item.unbind());
            }
        }
        PyFrozenSet::new(py, result.iter().map(|o| o.bind(py))).map(|b| b.unbind())
    }
}

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
