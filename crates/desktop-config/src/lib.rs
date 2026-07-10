//! Desktop configuration management with persistent settings for `TokenFleet` Switch.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Desktop config error types.
pub mod error;

/// Configuration management.
pub mod config;

/// Config types.
pub mod types;

pub use error::{Error, Result};
