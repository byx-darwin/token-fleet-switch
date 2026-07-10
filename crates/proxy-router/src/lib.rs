//! Model routing and channel selection for `TokenFleet` proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Router error types.
pub mod error;

/// Router engine.
pub mod router;

/// Channel selection strategies.
pub mod strategy;

/// Router types.
pub mod types;

pub use error::{Error, Result};
