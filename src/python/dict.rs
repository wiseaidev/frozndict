// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Python FrozenDict class implementation.
//!
//! [`FrozenDict`] is the PyO3 class that exposes the immutable dictionary to Python.
//! It wraps a shared [`PyMap`] and implements all the standard mapping protocol methods
//! (`__getitem__`, `__len__`, `__iter__`, `__contains__`, etc.).
//!
//! ## Design
//!
//! - All wrappers sharing the same underlying `PyMap` also share its caches
//! - `copy()` and `copy.copy()` return the same object (immutable semantics)
//! - `copy.deepcopy()` returns a new object with recursively deep-copied values
//! - All mutation methods raise `TypeError` with a descriptive message

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use pyo3::ffi::PyObject_GenericGetAttr;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyIterator, PyList, PyString, PyTuple, PyType};

use super::constructor::{from_dict, from_pairs};
use super::conversion::{
    deep_freeze_pairs, deep_freeze_value, dict_is_deeply_frozen, extract_pairs,
};
use super::error::{ACCESS_DENIED, MUTATION_ERROR};
use super::pyhash_key::compare_keys_result;
use super::storage::PyMap;
use super::types::Obj;

/// Python class representing an immutable dictionary.
///
/// `FrozenDict` is a PyO3 wrapper around a shared [`PyMap`] that provides Python's
/// mapping protocol while enforcing immutability. The class is marked as `frozen`,
/// meaning the underlying `inner` field cannot be mutated through Python.
///
/// # Fields
///
/// * `inner` - Shared reference to the underlying [`PyMap`] storage
///
/// # Copy Semantics
///
/// - `copy()` and `copy.copy()` return the same object (immutable, no need to clone)
/// - `copy.deepcopy()` returns a new object sharing the same keys with deep-copied values
///
/// # Examples
///
/// ```python
/// from frozendict import frozendict
///
/// # Basic construction
/// d = frozendict({'a': 1, 'b': 2})
/// assert d['a'] == 1
/// assert len(d) == 2
///
/// # Attempting mutation raises TypeError
/// try:
///     d['c'] = 3
/// except TypeError:
///     pass
/// ```
#[pyclass(name = "FrozenDict", frozen, subclass)]
pub struct FrozenDict {
    /// Shared reference to the underlying Python map storage.
    pub inner: Arc<PyMap>,
    /// Records whether supported nested built-in values were recursively frozen.
    pub(super) deeply_frozen: bool,
}

impl FrozenDict {
    /// Creates a new `FrozenDict` wrapping the given `PyMap`.
    ///
    /// # Arguments
    ///
    /// * `inner` - Shared reference to the [`PyMap`] storage
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` instance.
    pub fn new(inner: Arc<PyMap>) -> Self {
        Self {
            inner,
            deeply_frozen: false,
        }
    }

    /// Creates an instance whose contents are known to have deeply frozen values.
    ///
    /// # Arguments
    ///
    /// * `inner` - Shared reference to verified frozen storage
    ///
    /// # Returns
    ///
    /// A `FrozenDict` marked as deeply frozen.
    fn new_deep(inner: Arc<PyMap>) -> Self {
        Self {
            inner,
            deeply_frozen: true,
        }
    }

    /// Converts this `FrozenDict` into a Python object.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A Python object reference to this `FrozenDict`.
    pub fn into_py(self, py: Python) -> Py<PyAny> {
        Py::new(py, self).unwrap().into_any()
    }

    /// Returns the number of entries in the dictionary.
    ///
    /// # Returns
    ///
    /// The count of key-value pairs.
    #[inline]
    pub fn num_entries(&self) -> usize {
        self.inner.len()
    }

    /// Creates a `FrozenDict` from a vector of key-value pairs.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `pairs` - Vector of `(key, value)` pairs
    /// * `may_have_dups` - Whether the pairs may contain duplicate keys
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` instance.
    pub(super) fn from_pairs(
        py: Python,
        pairs: Vec<(Obj, Obj)>,
        may_have_dups: bool,
        deeply_frozen: bool,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: from_pairs(py, pairs, may_have_dups)?,
            deeply_frozen,
        })
    }

    /// Creates a Python object from key-value pairs.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `pairs` - Vector of `(key, value)` pairs
    /// * `may_have_dups` - Whether the pairs may contain duplicate keys
    ///
    /// # Returns
    ///
    /// A Python object reference to the new `FrozenDict`.
    fn into_py_object(py: Python, pairs: Vec<(Obj, Obj)>, may_have_dups: bool) -> PyResult<Obj> {
        let pairs = deep_freeze_pairs(py, pairs)?;
        let frozen = Self::from_pairs(py, pairs, may_have_dups, true)?;
        Ok(Py::new(py, frozen)?.into_any())
    }

    /// Creates a new deeply frozen wrapper around an owned private dictionary.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `dict` - A private dictionary whose values are already deeply frozen
    ///
    /// # Returns
    ///
    /// A Python object wrapping the dictionary without recopying its entries.
    fn from_owned_deep_dict(py: Python, dict: Bound<PyDict>) -> PyResult<Obj> {
        let len = dict.len();
        let inner = Arc::new(PyMap::from_owned_dict(dict.unbind(), len));
        Ok(Py::new(py, Self::new_deep(inner))?.into_any())
    }

    /// Copies this map and applies additions after recursively freezing their values.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `additions` - Entries to insert, with later equivalent keys taking precedence
    ///
    /// # Returns
    ///
    /// A new deeply frozen mapping object.
    fn with_deep_frozen_additions(&self, py: Python, additions: Vec<(Obj, Obj)>) -> PyResult<Obj> {
        let additions = deep_freeze_pairs(py, additions)?;
        let dict = self.inner.dict.bind(py).copy()?;
        for (key, value) in additions {
            dict.set_item(key.bind(py), value.bind(py))?;
        }
        Self::from_owned_deep_dict(py, dict)
    }

    /// Copies a deeply frozen base dictionary and overlays this map's entries.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `base` - A private dictionary whose values are already deeply frozen
    ///
    /// # Returns
    ///
    /// A new deeply frozen mapping object with this map taking precedence.
    fn with_deep_frozen_base(&self, py: Python, base: &Bound<PyDict>) -> PyResult<Obj> {
        let dict = base.copy()?;
        dict.update(self.inner.dict.bind(py).as_mapping())?;
        Self::from_owned_deep_dict(py, dict)
    }

    /// Builds a dictionary from an exact list or tuple of exact two-item tuples.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `source` - The candidate pair sequence
    ///
    /// # Returns
    ///
    /// The constructed dictionary when the sequence has the supported shape, or
    /// `None` when the caller should use the general pair-extraction path.
    fn dict_from_tuple_pairs<'py>(
        py: Python<'py>,
        source: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyDict>>> {
        if !source.is_exact_instance_of::<PyList>() && !source.is_exact_instance_of::<PyTuple>() {
            return Ok(None);
        }

        for item in source.try_iter()? {
            let item = item?;
            if !item.is_exact_instance_of::<PyTuple>() || item.cast::<PyTuple>()?.len() != 2 {
                return Ok(None);
            }
        }

        let dict = py
            .get_type::<PyDict>()
            .call1((source,))?
            .cast_into::<PyDict>()?;
        Ok(Some(dict))
    }
}

#[pymethods]
impl FrozenDict {
    /// Constructs a new `FrozenDict` from an optional source and keyword arguments.
    ///
    /// # Arguments
    ///
    /// * `source` - Optional source object (dict, iterable of pairs, or another FrozenDict)
    /// * `deep` - Recursively converts built-in mutable containers; defaults to true
    /// * `**kwargs` - Optional keyword arguments to add as key-value pairs
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` instance.
    ///
    /// # Behavior
    ///
    /// - Empty constructor: returns an empty deeply frozen `FrozenDict`
    /// - From another deeply frozen `FrozenDict`: shares backing storage
    /// - With `deep=true`: recursively freezes supported built-in container values
    /// - With `deep=false`: preserves input object references
    /// - From a Python `dict`: copies into private storage
    /// - From other mappings/iterables: extracts pairs via [`extract_pairs`]
    /// - With kwargs: combines source pairs with keyword arguments
    ///
    /// # Complexity
    ///
    /// - **Time**: O(N) for top-level entries and recursively visited values
    /// - **Space**: O(N) for the new map and converted containers
    #[new]
    #[pyo3(signature = (source=None, *, deep=true, **kwargs))]
    #[inline(always)]
    fn __new__(
        py: Python,
        source: Option<&Bound<PyAny>>,
        deep: bool,
        kwargs: Option<&Bound<PyDict>>,
    ) -> PyResult<Self> {
        if source.is_none() && kwargs.is_none_or(|k| k.is_empty()) {
            return Ok(Self::new_deep(Arc::new(PyMap::from_pairs(
                py,
                [],
                0,
                false,
            )?)));
        }

        if kwargs.is_none_or(|k| k.is_empty())
            && let Some(fd) = source.and_then(|src| src.extract::<PyRef<Self>>().ok())
            && (!deep || fd.deeply_frozen)
        {
            return Ok(fd.clone_shared());
        }

        if kwargs.is_none_or(|k| k.is_empty())
            && source.is_some_and(|src| src.is_instance_of::<PyDict>())
        {
            let d = source.unwrap().extract::<Py<PyDict>>()?;
            if !deep || dict_is_deeply_frozen(d.bind(py))? {
                let inner = from_dict(py, d)?;
                return Ok(if deep {
                    Self::new_deep(inner)
                } else {
                    Self::new(inner)
                });
            }
        }

        if kwargs.is_none_or(|k| k.is_empty())
            && let Some(src) = source
            && let Some(dict) = Self::dict_from_tuple_pairs(py, src)?
            && (!deep || dict_is_deeply_frozen(&dict)?)
        {
            let len = dict.len();
            let inner = Arc::new(PyMap::from_owned_dict(dict.unbind(), len));
            return Ok(if deep {
                Self::new_deep(inner)
            } else {
                Self::new(inner)
            });
        }

        let mut all_pairs: Vec<(Obj, Obj)> = Vec::new();
        let mut may_have_dups = false;

        if let Some(src) = source {
            let (pairs, dups) = extract_pairs(src)?;
            all_pairs.extend(pairs);
            may_have_dups |= dups;
        }

        if kwargs.is_some_and(|kw| !kw.is_empty()) {
            let kw = kwargs.unwrap();
            all_pairs.extend(kw.iter().map(|(k, v)| (k.unbind(), v.unbind())));
            may_have_dups = true;
        }

        if deep {
            all_pairs = deep_freeze_pairs(py, all_pairs)?;
        }

        Self::from_pairs(py, all_pairs, may_have_dups, deep)
    }

    /// Denies direct instance access to special methods while preserving Python's type slots.
    ///
    /// Operators such as `len(value)`, indexing, and hashing continue through their type
    /// slots, and pickle continues through the registered reduction protocol. Dunder names
    /// are unavailable through instance lookup. Generic lookup uses the Python C API with
    /// a live object pointer and a valid Python string, then adopts its owned result safely.
    ///
    /// # Arguments
    ///
    /// * `slf` - The dictionary instance
    /// * `name` - The requested attribute name
    ///
    /// # Errors
    ///
    /// Returns `AttributeError` when the requested name is a dunder attribute.
    #[pyo3(name = "__getattribute__")]
    fn get_attribute(slf: Py<Self>, py: Python, name: &Bound<PyString>) -> PyResult<Obj> {
        let name_text = name.to_str()?;
        if name_text.starts_with("__") && name_text.ends_with("__") {
            return Err(pyo3::exceptions::PyAttributeError::new_err(ACCESS_DENIED));
        }

        let instance = slf.into_bound(py);
        let attribute = unsafe {
            let result = PyObject_GenericGetAttr(instance.as_ptr(), name.as_ptr());
            Bound::from_owned_ptr_or_err(py, result)
        }?;
        Ok(attribute.unbind())
    }

    /// Returns the number of items in the dictionary.
    ///
    /// # Returns
    ///
    /// The count of key-value pairs.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) - cached length
    /// - **Space**: O(1)
    #[inline(always)]
    fn __len__(&self) -> usize {
        self.num_entries()
    }

    /// Returns `True` if the dictionary is non-empty, `False` otherwise.
    ///
    /// # Returns
    ///
    /// Boolean indicating whether the dictionary has any entries.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    #[inline(always)]
    fn __bool__(&self) -> bool {
        !self.inner.is_empty()
    }

    /// Checks if the dictionary contains the given key.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `key` - The key to look up
    ///
    /// # Returns
    ///
    /// `True` if the key exists, `False` otherwise.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortized (hash table lookup)
    /// - **Space**: O(1)
    #[inline(always)]
    fn __contains__(&self, py: Python, key: &Bound<PyAny>) -> PyResult<bool> {
        Ok(self.inner.get_item(py, key)?.is_some())
    }

    /// Returns the value for the given key.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `key` - The key to look up
    ///
    /// # Returns
    ///
    /// The value associated with the key.
    ///
    /// # Errors
    ///
    /// Raises `KeyError` if the key is not found.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortized (hash table lookup)
    /// - **Space**: O(1)
    #[inline(always)]
    fn __getitem__(&self, py: Python, key: &Bound<PyAny>) -> PyResult<Obj> {
        match self.inner.get_item(py, key)? {
            Some(value) => Ok(value.unbind()),
            None => Err(pyo3::exceptions::PyKeyError::new_err(key.clone().unbind())),
        }
    }

    /// Returns an iterator over the dictionary keys.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A Python iterator over keys in insertion order.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) to create iterator, O(n) to consume
    /// - **Space**: O(1)
    fn __iter__(&self, py: Python) -> PyResult<Py<PyIterator>> {
        self.inner.iter_keys(py)
    }

    /// Returns a string representation of the dictionary.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A string in the format `frozendict({key: value, ...})`.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) - formats all entries
    /// - **Space**: O(n) - allocates the output string
    fn __repr__(&self, py: Python) -> PyResult<String> {
        let n = self.inner.len();
        let estimated_capacity = 14 + n * 8;
        let mut out = String::with_capacity(estimated_capacity);
        out.push_str("frozendict({");
        let mut first = true;
        for (key, value) in self.inner.dict.bind(py).iter() {
            if !first {
                out.push_str(", ");
            }
            first = false;
            out.push_str(&key.repr()?.to_string());
            out.push_str(": ");
            out.push_str(&value.repr()?.to_string());
        }
        out.push_str("})");
        Ok(out)
    }

    /// Returns the string representation (same as `__repr__`).
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A string representation of the dictionary.
    fn __str__(&self, py: Python) -> PyResult<String> {
        self.__repr__(py)
    }

    /// Returns a new `FrozenDict` sharing the same backing storage.
    ///
    /// Since `FrozenDict` is immutable, this is a cheap operation that
    /// only increments the reference count.
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` instance sharing the same `PyMap`.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    fn clone_shared(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            deeply_frozen: self.deeply_frozen,
        }
    }

    /// Returns the hash of the dictionary.
    ///
    /// The hash is cached in the underlying `PyMap` and computed using
    /// Python-compatible pair hashing with recursion protection.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// The hash value as an `isize`.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) on first call (cached thereafter)
    /// - **Space**: O(1)
    fn __hash__(&self, py: Python) -> PyResult<isize> {
        self.inner.hash(py)
    }

    /// Checks equality with another object.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `other` - The object to compare with
    ///
    /// # Returns
    ///
    /// `True` if equal, `False` otherwise.
    ///
    /// # Behavior
    ///
    /// - Same `FrozenDict` instance: returns `True` immediately
    /// - Different `FrozenDict` with identical entries: returns `True`
    /// - Python `dict` with same entries: returns `True`
    /// - Otherwise: returns `False`
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) for same instance, O(n) for content comparison
    /// - **Space**: O(1)
    fn __eq__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<bool> {
        if let Ok(other_fd) = other.extract::<PyRef<Self>>() {
            if Arc::ptr_eq(&self.inner, &other_fd.inner) {
                return Ok(true);
            }
            if self.inner.has_identical_entries(py, &other_fd.inner) {
                return Ok(true);
            }
            return self.inner.dict.bind(py).eq(other_fd.inner.dict.bind(py));
        }
        if let Ok(d) = other.extract::<Py<PyDict>>() {
            return self.inner.dict.bind(py).eq(d.bind(py));
        }
        Ok(false)
    }

    /// Checks inequality with another object.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `other` - The object to compare with
    ///
    /// # Returns
    ///
    /// `True` if not equal, `False` otherwise.
    fn __ne__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<bool> {
        self.__eq__(py, other).map(|r| !r)
    }

    /// Returns the union of this dictionary with another.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `other` - The mapping to union with
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` containing entries from both dictionaries.
    /// On key collision, `other` takes precedence.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n + m) where n and m are the sizes of the two dictionaries
    /// - **Space**: O(n + m)
    fn __or__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Obj> {
        let (other_pairs, _) = extract_pairs(other)?;
        if self.deeply_frozen {
            return self.with_deep_frozen_additions(py, other_pairs);
        }
        let mut pairs = self.inner.pairs(py);
        pairs.reserve(other_pairs.len());
        pairs.extend(other_pairs);
        Self::into_py_object(py, pairs, true)
    }

    /// Returns the union with another dictionary (reverse order).
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `other` - The mapping to union with
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` containing entries from both dictionaries.
    /// On key collision, `self` takes precedence.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n + m)
    /// - **Space**: O(n + m)
    fn __ror__(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Obj> {
        if self.deeply_frozen
            && let Ok(other_frozen) = other.extract::<PyRef<Self>>()
            && other_frozen.deeply_frozen
        {
            return self.with_deep_frozen_base(py, other_frozen.inner.dict.bind(py));
        }
        if self.deeply_frozen
            && let Ok(other_dict) = other.extract::<Py<PyDict>>()
            && dict_is_deeply_frozen(other_dict.bind(py))?
        {
            return self.with_deep_frozen_base(py, other_dict.bind(py));
        }
        let (other_pairs, _) = extract_pairs(other)?;
        let mut pairs = other_pairs;
        pairs.reserve(self.inner.len());
        pairs.extend(self.inner.pairs(py));
        Self::into_py_object(py, pairs, true)
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    fn __setitem__(&self, _key: &Bound<PyAny>, _val: &Bound<PyAny>) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    fn __delitem__(&self, _key: &Bound<PyAny>) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    fn __setattr__(&self, _name: &str, _value: &Bound<PyAny>) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    fn __delattr__(&self, _name: &str) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn update(&self, _args: &Bound<PyAny>, _kwargs: Option<&Bound<PyAny>>) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    fn clear(&self) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    #[pyo3(signature = (*_args))]
    fn pop(&self, _args: &Bound<PyAny>) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    fn popitem(&self) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Raises `TypeError` - `FrozenDict` is immutable.
    ///
    /// # Errors
    ///
    /// Always raises `TypeError` with `MUTATION_ERROR` message.
    #[cold]
    #[pyo3(signature = (*_args))]
    fn setdefault(&self, _args: &Bound<PyAny>) -> PyResult<()> {
        Err(pyo3::exceptions::PyTypeError::new_err(MUTATION_ERROR))
    }

    /// Returns a reverse iterator over the dictionary keys.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A Python iterator over keys in reverse insertion order.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) to create the underlying dictionary iterator
    /// - **Space**: O(1)
    fn __reversed__(&self, py: Python) -> PyResult<Py<PyIterator>> {
        let iterator = self.inner.dict.bind(py).call_method0("__reversed__")?;
        Ok(iterator.cast::<PyIterator>()?.clone().unbind())
    }

    /// Returns the value for a key, or a default if not found.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `key` - The key to look up
    /// * `default` - Optional default value (defaults to `None`)
    ///
    /// # Returns
    ///
    /// The value if found, otherwise the default value.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1) amortized
    /// - **Space**: O(1)
    #[pyo3(signature = (key, default=None))]
    fn get(&self, py: Python, key: &Bound<PyAny>, default: Option<&Bound<PyAny>>) -> PyResult<Obj> {
        match self.inner.get_item(py, key)? {
            Some(value) => Ok(value.unbind()),
            None => Ok(default
                .map(|d| d.clone().unbind())
                .unwrap_or_else(|| py.None())),
        }
    }

    /// Returns a view object over the dictionary keys.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A `FrozenKeysView` object.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    fn keys(&self, py: Python) -> PyResult<Py<super::views::FrozenKeysView>> {
        Py::new(
            py,
            super::views::FrozenKeysView::new(Arc::clone(&self.inner)),
        )
    }

    /// Returns a view object over the dictionary values.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A `FrozenValuesView` object.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    fn values(&self, py: Python) -> PyResult<Py<super::views::FrozenValuesView>> {
        Py::new(
            py,
            super::views::FrozenValuesView::new(Arc::clone(&self.inner)),
        )
    }

    /// Returns a view object over the dictionary items.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A `FrozenItemsView` object.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    fn items(&self, py: Python) -> PyResult<Py<super::views::FrozenItemsView>> {
        Py::new(
            py,
            super::views::FrozenItemsView::new(Arc::clone(&self.inner)),
        )
    }

    /// Returns the same object (immutable semantics).
    ///
    /// Since `FrozenDict` is immutable, copying is a no-op.
    ///
    /// # Returns
    ///
    /// The same `FrozenDict` instance.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    #[inline(always)]
    fn copy(slf: Py<Self>) -> Py<Self> {
        slf
    }

    /// Returns the same object (immutable semantics).
    ///
    /// Used by the `copy` module's `copy()` function.
    ///
    /// # Returns
    ///
    /// The same `FrozenDict` instance.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(1)
    /// - **Space**: O(1)
    #[inline(always)]
    fn __copy__<'py>(slf: PyRef<'py, Self>) -> PyRef<'py, Self> {
        slf
    }

    /// Returns a new object with deep-copied values.
    ///
    /// The keys are shared (immutable), but values are recursively deep-copied.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `_memo` - Memoization dictionary (ignored, shares keys)
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` instance.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) to create new object
    /// - **Space**: O(1) for the wrapper (keys shared)
    fn __deepcopy__(&self, py: Python, _memo: &Bound<PyAny>) -> PyResult<Py<Self>> {
        Py::new(py, self.clone_shared())
    }

    /// Returns pickle serialization data.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A tuple `(class, (dict,))` for pickle reconstruction.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) to collect pairs
    /// - **Space**: O(n)
    fn __reduce__(&self, py: Python) -> PyResult<Obj> {
        let cls = py.get_type::<Self>().into_any().unbind();
        let d = self.inner.dict.bind(py).copy()?;
        let args = PyTuple::new(py, [d.into_any().unbind()])?;
        let args_obj = args.into_any().unbind();
        Ok(PyTuple::new(py, [cls, args_obj])?.into_any().unbind())
    }

    /// Returns a generic alias for type hinting.
    ///
    /// # Arguments
    ///
    /// * `cls` - The class type
    /// * `item` - The type parameter
    ///
    /// # Returns
    ///
    /// A `types.GenericAlias` object.
    #[classmethod]
    fn __class_getitem__(cls: &Bound<PyType>, item: Obj) -> PyResult<Obj> {
        let types = cls.py().import("types")?;
        let generic_alias = types.getattr("GenericAlias")?;
        Ok(generic_alias.call1((cls, item))?.unbind())
    }

    /// Creates a new `FrozenDict` from an iterable of keys with a constant value.
    ///
    /// # Arguments
    ///
    /// * `cls` - The class type
    /// * `py` - Python GIL token
    /// * `keys` - An iterable of keys
    /// * `value` - The value to assign to each key (defaults to `None`)
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` instance.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) where n is the number of keys
    /// - **Space**: O(n)
    #[classmethod]
    #[pyo3(signature = (keys, value=None))]
    fn fromkeys(
        cls: &Bound<PyType>,
        py: Python,
        keys: &Bound<PyAny>,
        value: Option<Obj>,
    ) -> PyResult<Obj> {
        let value = value.unwrap_or_else(|| py.None());
        let value = deep_freeze_value(
            py,
            value.into_bound(py),
            &mut HashSet::new(),
            &mut HashMap::new(),
        )?;
        let dict_type = py.get_type::<PyDict>();
        let dict = dict_type
            .getattr("fromkeys")?
            .call1((keys, value.bind(py)))?
            .cast_into::<PyDict>()?;
        let fd = Self::from_owned_deep_dict(py, dict)?;
        if cls.is(py.get_type::<Self>()) {
            return Ok(fd);
        }
        cls.call1((fd,)).map(|o| o.unbind())
    }

    /// Raises `AttributeError` - `__dir__` is not supported.
    ///
    /// # Errors
    ///
    /// Always raises `AttributeError` with `ACCESS_DENIED` message.
    fn __dir__(&self) -> PyResult<Vec<&str>> {
        Err(pyo3::exceptions::PyAttributeError::new_err(ACCESS_DENIED))
    }

    /// Returns a new `FrozenDict` with an additional key-value pair.
    ///
    /// If the key already exists, it is replaced with the new value.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `key` - The key to add or replace
    /// * `value` - The value to associate with the key
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` instance.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) to collect pairs
    /// - **Space**: O(n)
    fn set(&self, py: Python, key: Obj, value: Obj) -> PyResult<Obj> {
        if self.deeply_frozen {
            let value = deep_freeze_value(
                py,
                value.into_bound(py),
                &mut HashSet::new(),
                &mut HashMap::new(),
            )?;
            let dict = self.inner.dict.bind(py).copy()?;
            dict.set_item(key.bind(py), value.bind(py))?;
            return Self::from_owned_deep_dict(py, dict);
        }
        let mut pairs = self.inner.pairs(py);
        pairs.push((key, value));
        Self::into_py_object(py, pairs, true)
    }

    /// Returns a new `FrozenDict` with a key removed.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `key` - The key to remove
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` instance without the specified key.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) to filter pairs
    /// - **Space**: O(n)
    fn delete(&self, py: Python, key: &Bound<PyAny>) -> PyResult<Obj> {
        if self.deeply_frozen {
            let dict = self.inner.dict.bind(py).copy()?;
            if dict.get_item(key)?.is_some() {
                dict.del_item(key)?;
            }
            return Self::from_owned_deep_dict(py, dict);
        }
        let hash = key.hash()?;
        let mut pairs = Vec::with_capacity(self.inner.len());
        for (stored_key, value) in self.inner.pairs(py) {
            if stored_key.bind(py).hash()? == hash && compare_keys_result(stored_key.bind(py), key)?
            {
                continue;
            }
            pairs.push((stored_key, value));
        }

        Self::into_py_object(py, pairs, false)
    }

    /// Returns a new `FrozenDict` merged with another mapping.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `other` - The mapping to merge with
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` containing entries from both dictionaries.
    /// On key collision, `other` takes precedence.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n + m)
    /// - **Space**: O(n + m)
    fn merge(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Obj> {
        let (other_pairs, dups) = extract_pairs(other)?;
        if self.deeply_frozen {
            return self.with_deep_frozen_additions(py, other_pairs);
        }
        let mut pairs = self.inner.pairs(py);
        pairs.reserve(other_pairs.len());
        pairs.extend(other_pairs);
        Self::into_py_object(py, pairs, dups)
    }

    /// Returns a new `FrozenDict` with keys present in both this and another mapping.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `other` - The mapping to intersect with
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` containing only the intersecting keys.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n) expected for dictionary inputs
    /// - **Space**: O(k), where k is the number of matching keys
    fn intersection(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Obj> {
        if self.deeply_frozen
            && let Ok(other_dict) = other.extract::<Py<PyDict>>()
        {
            let other_dict = other_dict.bind(py);
            let result = PyDict::new(py);
            for (key, value) in self.inner.dict.bind(py).iter() {
                if other_dict.contains(&key)? {
                    result.set_item(key, value)?;
                }
            }
            return Self::from_owned_deep_dict(py, result);
        }
        let pairs: Vec<(Obj, Obj)> = self
            .inner
            .pairs(py)
            .into_iter()
            .filter(|(key, _)| other.get_item(key.bind(py)).is_ok())
            .collect();
        Self::into_py_object(py, pairs, false)
    }

    /// Returns a new `FrozenDict` with keys present in this but not in another mapping.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `other` - The mapping to compare with
    ///
    /// # Returns
    ///
    /// A new `FrozenDict` containing only the differing keys.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n + m) expected for dictionary inputs
    /// - **Space**: O(n) for the copied dictionary
    fn difference(&self, py: Python, other: &Bound<PyAny>) -> PyResult<Obj> {
        if self.deeply_frozen
            && let Ok(other_dict) = other.extract::<Py<PyDict>>()
        {
            let result = self.inner.dict.bind(py).copy()?;
            for (key, _) in other_dict.bind(py).iter() {
                if result.get_item(&key)?.is_some() {
                    result.del_item(&key)?;
                }
            }
            return Self::from_owned_deep_dict(py, result);
        }
        let pairs: Vec<(Obj, Obj)> = self
            .inner
            .pairs(py)
            .into_iter()
            .filter(|(key, _)| other.get_item(key.bind(py)).is_err())
            .collect();
        Self::into_py_object(py, pairs, false)
    }

    /// Returns an indented multi-line representation of the dictionary.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `num_spaces` - Number of spaces for indentation (defaults to 4)
    ///
    /// # Returns
    ///
    /// A formatted string with indented key-value pairs.
    ///
    /// # Complexity
    ///
    /// - **Time**: O(n)
    /// - **Space**: O(n × num_spaces)
    #[pyo3(signature = (num_spaces=4))]
    fn pretty_repr(&self, py: Python, num_spaces: usize) -> PyResult<String> {
        let indent = " ".repeat(num_spaces);
        let mut out = String::with_capacity(14 + self.num_entries() * (num_spaces + 4));
        out.push_str("frozendict({\n");
        for (key, value) in self.inner.dict.bind(py).iter() {
            out.push_str(&indent);
            out.push_str(&key.repr()?.to_string());
            out.push_str(": ");
            out.push_str(&value.repr()?.to_string());
            out.push_str(",\n");
        }
        out.push_str("})");
        Ok(out)
    }
}

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
