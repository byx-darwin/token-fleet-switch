//! Desktop application core types and utilities for `TokenFleet` Switch.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Desktop core error types.
pub mod error;

/// Core types.
pub mod types;

pub use error::{Error, Result};
