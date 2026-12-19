// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Python hash and comparison helpers.
//!
//! Provides functions for Python-compatible key comparison with proper error handling.
//! The main function is [`compare_keys_result`], which performs Python equality
//! while propagating exceptions rather than silently converting them to `false`.
//!
//! ## Design
//!
//! - Fast path for exact built-in strings: compare by string contents
//! - Fast path for identity: same object pointer = equal
//! - Fallback to Python's `__eq__` for all other cases
//! - All exceptions from `__eq__` are propagated, not suppressed

use pyo3::prelude::*;
use pyo3::types::PyString;

/// Compares two Python keys with proper error handling.
///
/// This function provides Python semantics for key comparison:
/// - Returns `true` if the objects are identical (same pointer)
/// - Returns `true` if both are exact built-in strings with equal contents
/// - Delegates to Python's `__eq__` for all other cases
/// - Propagates exceptions from user-defined `__eq__` implementations
///
/// # Arguments
///
/// * `a` - First key to compare
/// * `b` - Second key to compare
///
/// # Returns
///
/// `Ok(true)` if keys are equal, `Ok(false)` if not equal, or `Err` if comparison fails.
///
/// # Examples
///
/// ```ignore
/// use pyo3::prelude::*;
/// use frozendict::python::pyhash_key::compare_keys_result;
///
/// // Same object
/// assert!(compare_keys_result(&obj, &obj)?);
///
/// // Different but equal strings
/// assert!(compare_keys_result(&"a".into_py(py), &"a".into_py(py))?);
/// ```
#[inline(always)]
pub fn compare_keys_result(a: &Bound<PyAny>, b: &Bound<PyAny>) -> PyResult<bool> {
    if a.is(b) {
        return Ok(true);
    }

    if a.is_exact_instance_of::<PyString>()
        && b.is_exact_instance_of::<PyString>()
        && let (Ok(a), Ok(b)) = (a.cast::<PyString>(), b.cast::<PyString>())
        && let (Ok(a), Ok(b)) = (a.to_str(), b.to_str())
    {
        return Ok(a == b);
    }

    a.eq(b)
}

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
