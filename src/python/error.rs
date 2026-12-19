// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! Error constants for FrozenDict.
//!
//! Provides error message constants used throughout the Python binding.

/// Error message raised when attempting to mutate a FrozenDict.
///
/// This constant is used for all mutation methods (`__setitem__`, `__delitem__`,
/// `clear`, `pop`, `popitem`, `update`, `setdefault`) to indicate that frozendict
/// objects are immutable.
pub const MUTATION_ERROR: &str = "'frozendict' object does not support mutation";

/// Error message for access denied errors.
///
/// This constant is reserved for future use in access control scenarios.
pub const ACCESS_DENIED: &str = "Access is Denied!";

// Copyright 2026 Mahmoud Harmouch.
//
// Licensed under the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.
