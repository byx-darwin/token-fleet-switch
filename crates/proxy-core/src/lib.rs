//! Core middleware trait and server engine for `TokenFleet` proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

/// Proxy core error types.
pub mod error;

/// Middleware trait definition.
pub mod middleware;

/// Server engine.
pub mod server;

/// Authentication utilities.
pub mod auth;

/// Request extensions.
pub mod extensions;

/// Configuration types.
pub mod config;

/// Core types.
pub mod types;

pub use error::{Error, Result};
