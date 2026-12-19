// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Type aliases for Python bindings.
//!
//! Provides type aliases used throughout the Python binding layer.

use pyo3::prelude::*;

/// Type alias for an unbound Python object.
///
/// `Py<PyAny>` represents a Python object without a lifetime-bound GIL token,
/// allowing it to be stored in Rust structures and moved across thread boundaries
/// (with proper GIL management).
pub type Obj = Py<PyAny>;

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
