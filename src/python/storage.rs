//! Python storage backend with caching.
//!
//! [`PyMap`] wraps a CPython `PyDict` and adds lazy caching for performance-critical
//! operations while maintaining full Python semantic compatibility through delegation.
//!
//! ## Design
//!
//! The storage backend delegates all dictionary operations to a CPython `PyDict` to ensure
//! full Python compatibility (hash semantics, equality, subclass behavior, etc.). Performance
//! is achieved through lazy caching:
//!
//! - **Hash cache**: Atomic cache for the computed Python hash
//! - **Tuple caches**: `OnceLock`-cached tuples for keys, values, and items iteration
//! - **String lookup cache**: One-entry cache for repeated exact string lookups

//!
//! ## Hash Computation
//!
//! The hash is computed using CPython's tuple hash algorithm to match Python's frozendict
//! semantics. The constants (`PY_TUPLE_P1`, `PY_TUPLE_P2`, `PY_TUPLE_P5`, `PY_TUPLE_ROTATE`)
//! are derived from CPython's source for 64-bit and 32-bit architectures.
//!
//! ## See Also
//!
//! - [CPython tuple hash implementation](https://github.com/python/cpython) - Source reference for hash constants
//! - [Python data model - hashing](https://docs.python.org/3/reference/datamodel.html#object.__hash__) - Python hash semantics

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyIterator, PyString, PyTuple};

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use super::types::Obj;

/// CPython tuple hash constant P1 (64-bit).
#[cfg(target_pointer_width = "64")]
const PY_TUPLE_P1: usize = 11_400_714_785_074_694_791u64 as usize;
/// CPython tuple hash constant P2 (64-bit).
#[cfg(target_pointer_width = "64")]
const PY_TUPLE_P2: usize = 14_029_467_366_897_019_727u64 as usize;
/// CPython tuple hash constant P5 (64-bit).
#[cfg(target_pointer_width = "64")]
const PY_TUPLE_P5: usize = 2_870_177_450_012_602_261u64 as usize;
/// CPython tuple hash rotation amount (64-bit).
#[cfg(target_pointer_width = "64")]
const PY_TUPLE_ROTATE: u32 = 31;

/// CPython tuple hash constant P1 (32-bit).
#[cfg(target_pointer_width = "32")]
const PY_TUPLE_P1: usize = 2_654_435_761;
/// CPython tuple hash constant P2 (32-bit).
#[cfg(target_pointer_width = "32")]
const PY_TUPLE_P2: usize = 2_246_822_519;
/// CPython tuple hash constant P5 (32-bit).
#[cfg(target_pointer_width = "32")]
const PY_TUPLE_P5: usize = 374_761_393;
/// CPython tuple hash rotation amount (32-bit).
#[cfg(target_pointer_width = "32")]
const PY_TUPLE_ROTATE: u32 = 13;

/// Computes a CPython-compatible tuple hash for a key-value pair.
///
/// Uses CPython's tuple hash algorithm to match Python's frozendict semantics.
/// The algorithm processes two lanes (key hash and value hash) through multiplicative
/// mixing and rotation.
///
/// # Arguments
///
/// * `key_hash` - Python hash of the key
/// * `value_hash` - Python hash of the value
///
/// # Returns
///
/// A CPython-compatible hash for the key-value pair.
///
/// # Algorithm
///
/// ```text
/// acc = P5
/// for lane in [key_hash, value_hash]:
///     acc = acc + (lane * P2)
///     acc = rotate_left(acc, ROTATE)
///     acc = acc * P1
/// acc = acc + (2 ^ (P5 ^ 3527539))
/// if acc == usize::MAX: return 1546275796
/// return acc
/// ```
#[inline(always)]
fn python_pair_hash(key_hash: isize, value_hash: isize) -> usize {
    let mut acc = PY_TUPLE_P5;
    for lane in [key_hash as usize, value_hash as usize] {
        acc = acc.wrapping_add(lane.wrapping_mul(PY_TUPLE_P2));
        acc = acc.rotate_left(PY_TUPLE_ROTATE);
        acc = acc.wrapping_mul(PY_TUPLE_P1);
    }
    acc = acc.wrapping_add(2usize ^ (PY_TUPLE_P5 ^ 3_527_539usize));
    if acc == usize::MAX {
        1_546_275_796usize
    } else {
        acc
    }
}

/// Bit shuffling function for hash finalization.
///
/// Used to improve hash distribution by mixing bits before final hash computation.
/// This matches CPython's bit shuffling approach for frozendict.
///
/// # Arguments
///
/// * `hash` - The hash value to shuffle
///
/// # Returns
///
/// The shuffled hash value.
#[inline(always)]
fn python_shuffle_bits(hash: usize) -> usize {
    ((hash ^ 89_869_747usize) ^ (hash << 16)).wrapping_mul(3_644_798_167usize)
}

/// Python storage backend with lazy caching.
///
/// Wraps a CPython `PyDict` and adds performance-critical caching layers while
/// maintaining full Python semantic compatibility through delegation.
///
/// # Fields
///
/// * `dict` - The underlying CPython dictionary storing all key-value pairs
/// * `len` - Cached length of the dictionary
/// * `hash_cache` - Atomic cache for the computed Python hash (sentinel: -1)
/// * `first_string_lookup` - One-entry cache for repeated exact string lookups
/// * `string_lookup_cache_disabled` - Indicates that distinct lookup keys were observed
/// * `identity_sequence` - Cached identity sequence for order-independent operations
/// * `keys_tuple` - `OnceLock`-cached tuple of keys for fast iteration
/// * `values_tuple` - `OnceLock`-cached tuple of values for fast iteration
/// * `items_tuple` - `OnceLock`-cached tuple of (key, value) pairs for fast iteration
pub struct PyMap {
    pub dict: Py<PyDict>,
    len: usize,
    hash_cache: AtomicIsize,
    first_string_lookup: OnceLock<(Py<PyString>, Obj)>,
    string_lookup_cache_disabled: AtomicBool,

    identity_sequence: OnceLock<Box<[usize]>>,
    keys_tuple: OnceLock<Py<PyTuple>>,
    values_tuple: OnceLock<Py<PyTuple>>,
    items_tuple: OnceLock<Py<PyTuple>>,
}

impl PyMap {
    /// Creates a new `PyMap` from a CPython dictionary.
    ///
    /// Copies the source dictionary to ensure immutability.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `source` - The source CPython dictionary to copy
    ///
    /// # Returns
    ///
    /// A new `PyMap` wrapping a copy of the source dictionary.
    pub fn from_dict(py: Python, source: &Bound<'_, PyDict>) -> PyResult<Self> {
        let dict = source.copy()?.unbind();
        let len = dict.bind(py).len();
        Ok(Self::new(dict, len))
    }

    /// Wraps an owned private dictionary without copying its entries.
    ///
    /// The dictionary must not be mutated after it is passed here.
    ///
    /// # Arguments
    ///
    /// * `dict` - An owned dictionary whose storage is private to this map
    /// * `len` - The current dictionary length
    ///
    /// # Returns
    ///
    /// A new `PyMap` with fresh operation caches.
    pub fn from_owned_dict(dict: Py<PyDict>, len: usize) -> Self {
        Self::new(dict, len)
    }

    /// Creates a new `PyMap` from an iterator of key-value pairs.
    ///
    /// Delegates to CPython's `PyDict` for handling deduplication and hash computation.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `pairs` - Iterator of `(key, value)` pairs
    /// * `_expected_len` - Hint for capacity (currently unused)
    /// * `_may_have_dups` - Whether duplicates may exist (currently unused)
    ///
    /// # Returns
    ///
    /// A new `PyMap` containing all key-value pairs.
    pub fn from_pairs<I>(
        py: Python,
        pairs: I,
        _expected_len: usize,
        _may_have_dups: bool,
    ) -> PyResult<Self>
    where
        I: IntoIterator<Item = (Obj, Obj)>,
    {
        let dict = PyDict::new(py);
        for (key, value) in pairs {
            dict.set_item(key.bind(py), value.bind(py))?;
        }
        let len = dict.len();
        Ok(Self::new(dict.unbind(), len))
    }

    /// Creates a new `PyMap` with initialized caches.
    ///
    /// # Arguments
    ///
    /// * `dict` - The underlying CPython dictionary
    /// * `len` - The length of the dictionary
    ///
    /// # Returns
    ///
    /// A new `PyMap` with all caches initialized to empty/uncached state.
    fn new(dict: Py<PyDict>, len: usize) -> Self {
        Self {
            dict,
            len,
            hash_cache: AtomicIsize::new(-1),
            first_string_lookup: OnceLock::new(),
            string_lookup_cache_disabled: AtomicBool::new(false),

            identity_sequence: OnceLock::new(),
            keys_tuple: OnceLock::new(),
            values_tuple: OnceLock::new(),
            items_tuple: OnceLock::new(),
        }
    }

    /// Computes the Python hash of the frozendict.
    ///
    /// Uses lazy caching: the hash is computed once and stored atomically.
    /// Subsequent calls return the cached value without recomputation.
    ///
    /// The hash is computed using CPython's frozendict algorithm:
    /// - XOR of shuffled pair hashes for all entries
    /// - Finalization with multiplicative mixing and bit shifts
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// The Python hash value as an `isize`.
    ///
    /// # Notes
    ///
    /// - Uses a recursion guard to prevent stack overflow on recursive structures
    /// - Sentinel value `-1` indicates uncached state
    pub fn hash(&self, py: Python) -> PyResult<isize> {
        let cached = self.hash_cache.load(Ordering::Relaxed);
        if cached != -1 {
            return Ok(cached);
        }

        struct RecursiveHashGuard;
        impl RecursiveHashGuard {
            fn enter(py: Python<'_>) -> PyResult<Self> {
                let result = unsafe {
                    pyo3::ffi::Py_EnterRecursiveCall(c" while hashing a frozendict".as_ptr())
                };
                if result != 0 {
                    Err(pyo3::PyErr::fetch(py))
                } else {
                    Ok(Self)
                }
            }
        }
        impl Drop for RecursiveHashGuard {
            fn drop(&mut self) {
                unsafe { pyo3::ffi::Py_LeaveRecursiveCall() }
            }
        }

        let _recursion_guard = RecursiveHashGuard::enter(py)?;
        let mut hash = 0usize;
        for (key, value) in self.dict.bind(py).iter() {
            let key_hash = key.hash()?;
            let value_hash = value.hash()?;
            hash ^= python_shuffle_bits(python_pair_hash(key_hash, value_hash));
        }
        hash ^= (self.len + 1).wrapping_mul(1_927_868_237usize);
        hash ^= (hash >> 11) ^ (hash >> 25);
        hash = hash
            .wrapping_mul(69_069usize)
            .wrapping_add(907_133_923usize);
        if hash == usize::MAX {
            hash = 590_923_713usize;
        }
        let result = hash as isize;
        self.hash_cache.store(result, Ordering::Relaxed);
        Ok(result)
    }

    /// Returns the number of entries in the dictionary.
    ///
    /// # Returns
    ///
    /// The cached length of the dictionary.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the dictionary is empty.
    ///
    /// # Returns
    ///
    /// `true` if the dictionary has no entries, `false` otherwise.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the value for `key`, or `None` if not found.
    ///
    /// Uses a one-entry cache for repeated exact string lookups. The cache
    /// retains a strong reference to the string to prevent pointer reuse.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `key` - The key to look up
    ///
    /// # Returns
    ///
    /// The value if found, or `None` otherwise.
    #[inline]
    pub fn get_item<'py>(
        &self,
        py: Python<'py>,
        key: &Bound<'py, PyAny>,
    ) -> PyResult<Option<Bound<'py, PyAny>>> {
        let mut cache_disabled = self.string_lookup_cache_disabled.load(Ordering::Relaxed);
        if !cache_disabled && let Some((cached_key, cached_value)) = self.first_string_lookup.get()
        {
            if cached_key.as_ptr() == key.as_ptr() {
                return Ok(Some(cached_value.bind(py).clone()));
            }
            cache_disabled = true;
            self.string_lookup_cache_disabled
                .store(true, Ordering::Relaxed);
        }

        let value = self.dict.bind(py).get_item(key)?;
        if !cache_disabled
            && self.first_string_lookup.get().is_none()
            && key.is_exact_instance_of::<PyString>()
            && let Some(value) = value.as_ref()
            && let Ok(string) = key.cast::<PyString>()
        {
            let _ = self
                .first_string_lookup
                .set((string.clone().unbind(), value.clone().unbind()));
        }
        Ok(value)
    }

    /// Checks if two `PyMap` instances have identical entries by pointer identity.
    ///
    /// Checks first-entry identity before comparing cached key/value pointer
    /// sequences. This avoids building full sequences for unrelated maps.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    /// * `other` - The other `PyMap` to compare with
    ///
    /// # Returns
    ///
    /// `true` if both maps have the same key/value object identities, `false` otherwise.
    pub fn has_identical_entries(&self, py: Python<'_>, other: &Self) -> bool {
        if self.len != other.len {
            return false;
        }
        if self.len == 0 {
            return true;
        }

        let mut left_entries = self.dict.bind(py).iter();
        let mut right_entries = other.dict.bind(py).iter();
        let Some((left_key, left_value)) = left_entries.next() else {
            return false;
        };
        let Some((right_key, right_value)) = right_entries.next() else {
            return false;
        };
        if !left_key.is(&right_key) || !left_value.is(&right_value) {
            return false;
        }

        self.identity_sequence(py) == other.identity_sequence(py)
    }

    /// Computes the identity sequence for the dictionary.
    ///
    /// Returns a slice of pointer addresses for all keys and values in insertion order.
    /// This is cached and used for fast identity-based equality checks.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A slice of pointer addresses `[key_ptr, value_ptr, ...]`.
    fn identity_sequence(&self, py: Python<'_>) -> &[usize] {
        self.identity_sequence.get_or_init(|| {
            let mut pointers = Vec::with_capacity(self.len.saturating_mul(2));
            for (key, value) in self.dict.bind(py).iter() {
                pointers.push(key.as_ptr() as usize);
                pointers.push(value.as_ptr() as usize);
            }
            pointers.into_boxed_slice()
        })
    }

    /// Returns all key-value pairs as Python objects.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A vector of `(key, value)` pairs as unbound Python objects.
    pub fn pairs(&self, py: Python<'_>) -> Vec<(Obj, Obj)> {
        self.dict
            .bind(py)
            .iter()
            .map(|(key, value)| (key.unbind(), value.unbind()))
            .collect()
    }

    /// Returns an iterator over keys with tuple caching.
    ///
    /// The first call builds and caches a tuple of all keys. Subsequent calls
    /// reuse the cached tuple, avoiding reconstruction overhead.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A Python iterator over the keys.
    pub fn iter_keys(&self, py: Python) -> PyResult<Py<PyIterator>> {
        cached_tuple_iterator(py, &self.keys_tuple, || {
            let tuple = PyTuple::new(py, self.dict.bind(py).keys())?;
            Ok(tuple.unbind())
        })
    }

    /// Returns an iterator over values with tuple caching.
    ///
    /// The first call builds and caches a tuple of all values. Subsequent calls
    /// reuse the cached tuple, avoiding reconstruction overhead.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A Python iterator over the values.
    pub fn iter_values(&self, py: Python) -> PyResult<Py<PyIterator>> {
        cached_tuple_iterator(py, &self.values_tuple, || {
            let tuple = PyTuple::new(py, self.dict.bind(py).values())?;
            Ok(tuple.unbind())
        })
    }

    /// Returns an iterator over (key, value) pairs with tuple caching.
    ///
    /// The first call builds and caches a tuple of (key, value) tuples. Subsequent
    /// calls reuse the cached tuple, avoiding reconstruction overhead.
    ///
    /// # Arguments
    ///
    /// * `py` - Python GIL token
    ///
    /// # Returns
    ///
    /// A Python iterator over (key, value) pairs.
    pub fn iter_items(&self, py: Python) -> PyResult<Py<PyIterator>> {
        cached_tuple_iterator(py, &self.items_tuple, || {
            let dict = self.dict.bind(py);
            let mut pairs = Vec::with_capacity(self.len);
            for (key, value) in dict.iter() {
                let pair = PyTuple::new(py, [key, value])?;
                pairs.push(pair.into_any().unbind());
            }
            Ok(PyTuple::new(py, pairs)?.unbind())
        })
    }
}

/// Helper function for cached tuple iteration.
///
/// Checks if a tuple is already cached in the `OnceLock`. If so, returns an
/// iterator over it. Otherwise, builds the tuple using the provided function,
/// caches it, and returns an iterator.
///
/// # Type Parameters
///
/// * `F` - Function type that builds the tuple
///
/// # Arguments
///
/// * `py` - Python GIL token
/// * `cache` - The `OnceLock` containing the cached tuple
/// * `build` - Function to build the tuple if not cached
///
/// # Returns
///
/// A Python iterator over the tuple's elements.
fn cached_tuple_iterator<'py, F>(
    py: Python<'py>,
    cache: &OnceLock<Py<PyTuple>>,
    build: F,
) -> PyResult<Py<PyIterator>>
where
    F: FnOnce() -> PyResult<Py<PyTuple>>,
{
    if let Some(tuple) = cache.get() {
        return tuple.bind(py).try_iter().map(|it| it.unbind());
    }
    let candidate = build()?;
    let _ = cache.set(candidate);
    cache
        .get()
        .expect("tuple cache should be initialized")
        .bind(py)
        .try_iter()
        .map(|it| it.unbind())
}
