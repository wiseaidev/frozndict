// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Type conversion helpers for FrozenDict construction.
//!
//! Provides functions to extract key-value pairs from various Python sources:
//! - [`deep_freeze_value`] - Recursively freezes supported built-in containers
//! - [`extract_pairs`] - Extracts pairs from dicts, FrozenDicts, mappings, or iterables

use std::collections::{HashMap, HashSet};
use std::ptr::{addr_of_mut, null_mut};

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::ffi::{
    Py_TYPE, PyBool_Type, PyBytes_Type, PyComplex_Type, PyDict_Next, PyFloat_Type, PyLong_Type,
    PyObject, PyUnicode_Type,
};
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyDict, PyFrozenSet, PyList, PyMemoryView, PySet, PyTuple};

use super::dict::FrozenDict;
use super::types::Obj;

/// Recursively converts built-in mutable containers to immutable equivalents.
///
/// Lists and tuples become tuples, dictionaries become `FrozenDict`, sets
/// become frozensets, and bytearrays and memoryviews become bytes. Cyclic
/// container graphs are rejected because they cannot be represented by immutable output types.
///
/// # Arguments
///
/// * `py` - Python GIL token
/// * `value` - The value to recursively freeze
/// * `active` - Identity set for detecting recursive container graphs
/// * `memo` - Cache preserving aliases for previously frozen objects
///
/// # Returns
///
/// An unbound Python object with supported nested containers frozen.
pub fn deep_freeze_value(
    py: Python<'_>,
    value: Bound<'_, PyAny>,
    active: &mut HashSet<usize>,
    memo: &mut HashMap<usize, Obj>,
) -> PyResult<Obj> {
    if value.is_none() || unsafe { is_immutable_builtin_type(value.as_ptr()) } {
        return Ok(value.unbind());
    }

    if let Ok(frozen) = value.extract::<PyRef<FrozenDict>>()
        && frozen.deeply_frozen
    {
        return Ok(value.unbind());
    }

    let is_container = value.is_instance_of::<PyByteArray>()
        || value.is_instance_of::<PyMemoryView>()
        || value.is_instance_of::<PyList>()
        || value.is_instance_of::<PyTuple>()
        || value.is_instance_of::<PyDict>()
        || value.is_instance_of::<PySet>()
        || value.is_instance_of::<PyFrozenSet>()
        || value.extract::<PyRef<FrozenDict>>().is_ok();

    if !is_container {
        return Ok(value.unbind());
    }

    let identity = value.as_ptr() as usize;
    if let Some(frozen) = memo.get(&identity) {
        return Ok(frozen.clone_ref(py));
    }
    if !active.insert(identity) {
        return Err(PyValueError::new_err(
            "deep freezing does not support cyclic container graphs",
        ));
    }

    let frozen = if value.is_instance_of::<PyByteArray>() || value.is_instance_of::<PyMemoryView>()
    {
        py.import("builtins")?
            .getattr("bytes")?
            .call1((value,))?
            .unbind()
    } else if let Ok(items) = value.cast::<PyList>() {
        let values = items
            .iter()
            .map(|item| deep_freeze_value(py, item, active, memo))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, values.iter().map(|item| item.bind(py)))?
            .into_any()
            .unbind()
    } else if let Ok(items) = value.cast::<PyTuple>() {
        let values = items
            .iter()
            .map(|item| deep_freeze_value(py, item, active, memo))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, values.iter().map(|item| item.bind(py)))?
            .into_any()
            .unbind()
    } else if let Ok(items) = value.cast::<PyDict>() {
        let mut pairs = Vec::with_capacity(items.len());
        for (key, item) in items.iter() {
            pairs.push((key.unbind(), deep_freeze_value(py, item, active, memo)?));
        }
        let frozen_dict = FrozenDict::from_pairs(py, pairs, false, true)?;
        Py::new(py, frozen_dict)?.into_any()
    } else if let Ok(items) = value.extract::<PyRef<FrozenDict>>() {
        let mut pairs = Vec::with_capacity(items.inner.len());
        for (key, item) in items.inner.pairs(py) {
            pairs.push((
                key,
                deep_freeze_value(py, item.into_bound(py), active, memo)?,
            ));
        }
        let frozen_dict = FrozenDict::from_pairs(py, pairs, false, true)?;
        Py::new(py, frozen_dict)?.into_any()
    } else {
        let values = value
            .try_iter()?
            .map(|item| deep_freeze_value(py, item?, active, memo))
            .collect::<PyResult<Vec<_>>>()?;
        let list = PyList::new(py, values.iter().map(|item| item.bind(py)))?;
        py.import("builtins")?
            .getattr("frozenset")?
            .call1((list,))?
            .unbind()
    };

    active.remove(&identity);
    memo.insert(identity, frozen.clone_ref(py));
    Ok(frozen)
}

/// Recursively freezes a sequence of Python key-value pairs.
///
/// Shared input containers map to shared immutable results, while cycles raise
/// `ValueError` through [`deep_freeze_value`].
///
/// # Arguments
///
/// * `py` - Python GIL token
/// * `pairs` - Mapping entries whose values should be frozen; keys are preserved
///
/// # Returns
///
/// The entries with recursively frozen values and original keys.
pub fn deep_freeze_pairs(py: Python<'_>, pairs: Vec<(Obj, Obj)>) -> PyResult<Vec<(Obj, Obj)>> {
    let mut active = HashSet::new();
    let mut memo = HashMap::new();
    pairs
        .into_iter()
        .map(|(key, value)| {
            Ok((
                key,
                deep_freeze_value(py, value.into_bound(py), &mut active, &mut memo)?,
            ))
        })
        .collect()
}

/// Checks whether every mapping value is already deeply frozen.
///
/// This fast path allows immutable-only Python dictionaries to use CPython's
/// dictionary copy implementation without materializing an intermediate pair list.
/// The dictionary remains bound while `PyDict_Next` returns borrowed value pointers;
/// each pointer is promoted to a Python-bound object before it is inspected.
///
/// # Arguments
///
/// * `source` - The dictionary to inspect
///
/// # Returns
///
/// `true` when the dictionary can be safely copied without converting values.
pub fn dict_is_deeply_frozen(source: &Bound<PyDict>) -> PyResult<bool> {
    let mut position = 0;
    let mut key = null_mut();
    let mut value = null_mut();

    while unsafe { PyDict_Next(source.as_ptr(), &mut position, &mut key, &mut value) } != 0 {
        if unsafe { is_immutable_builtin_type(value) } {
            continue;
        }
        let value = unsafe { Bound::from_borrowed_ptr(source.py(), value) };
        if !value_is_deeply_frozen(&value)? {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Checks whether a live Python object has a built-in immutable scalar type.
///
/// # Safety
///
/// `value` must be a non-null pointer to a live Python object while the GIL is held.
unsafe fn is_immutable_builtin_type(value: *mut PyObject) -> bool {
    let value_type = unsafe { Py_TYPE(value) };
    value_type == addr_of_mut!(PyLong_Type)
        || value_type == addr_of_mut!(PyUnicode_Type)
        || value_type == addr_of_mut!(PyBool_Type)
        || value_type == addr_of_mut!(PyFloat_Type)
        || value_type == addr_of_mut!(PyComplex_Type)
        || value_type == addr_of_mut!(PyBytes_Type)
}

/// Checks whether a value contains only supported deeply immutable values.
///
/// Tuples and frozensets are checked recursively, while arbitrary user-defined
/// objects are treated as immutable because their mutability cannot be inferred
/// safely or consistently from Python-level introspection.
///
/// # Arguments
///
/// * `value` - The Python value to inspect
///
/// # Returns
///
/// `true` when the value is recognized as deeply frozen, otherwise `false`.
fn value_is_deeply_frozen(value: &Bound<PyAny>) -> PyResult<bool> {
    if value.is_none() || unsafe { is_immutable_builtin_type(value.as_ptr()) } {
        return Ok(true);
    }

    if let Ok(frozen) = value.extract::<PyRef<FrozenDict>>() {
        return Ok(frozen.deeply_frozen);
    }

    if let Ok(items) = value.cast::<PyTuple>() {
        for item in items.iter() {
            if !value_is_deeply_frozen(&item)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }

    if value.is_instance_of::<PyFrozenSet>() {
        for item in value.try_iter()? {
            if !value_is_deeply_frozen(&item?)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }

    Ok(!(value.is_instance_of::<PyByteArray>()
        || value.is_instance_of::<PyMemoryView>()
        || value.is_instance_of::<PyList>()
        || value.is_instance_of::<PyDict>()
        || value.is_instance_of::<PySet>()))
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
            pairs.push((k.unbind(), v.unbind()));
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
        pairs.push((k.unbind(), v.unbind()));
    }
    Ok((pairs, true))
}

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
