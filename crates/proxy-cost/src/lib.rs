//! Cost calculation and tracking for `TokenFleet` proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Cost error types.
pub mod error;

/// Cost calculator.
pub mod cost;

/// Cost types.
pub mod types;

pub use error::{Error, Result};
