//! Storage traits and `SQLite` implementation for `TokenFleet` proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Storage error types.
pub mod error;

/// Repository traits.
pub mod repository;

/// SQLite implementation.
pub mod sqlite;

/// Data types.
pub mod types;

pub use error::{Error, Result};
pub use repository::*;
pub use types::*;
