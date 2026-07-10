//! Schema and response compression to reduce token usage for `TokenFleet` proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Compression error types.
pub mod error;

/// Compression engine.
pub mod compress;

/// Compression types.
pub mod types;

pub use error::{Error, Result};
