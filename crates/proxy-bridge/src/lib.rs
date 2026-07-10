//! API protocol bridge for translating between `LLM` API formats.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Bridge error types.
pub mod error;

/// Bridge engine.
pub mod bridge;

/// Bridge types.
pub mod types;

pub use error::{Error, Result};
